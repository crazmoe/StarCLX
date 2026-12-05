/*
 * Dünne Schicht zwischen Rust und libbaresip.
 *
 * baresip/re sind nicht thread-sicher: alles läuft auf dem Thread, der
 * sfsip_run() aufruft. Andere Threads schicken Befehle über sfsip_cmd(),
 * die per mqueue in diesen Thread übergeben werden. Ereignisse gehen über
 * einen Callback zurück an Rust (ebenfalls auf dem baresip-Thread).
 */

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <re.h>
#include <rem.h>
#include <baresip.h>
/* re_dbg.h verlangt beides; MSVC kennt #warning nicht */
#define DEBUG_MODULE "sfsip"
#define DEBUG_LEVEL 7
#include <re_dbg.h>
#include "rxgain.h"
#include <rnnoise.h>
#include <openssl/evp.h>
#include <openssl/ssl.h>
#include <openssl/x509.h>
#ifdef _WIN32
#include <windows.h>
#include <wincrypt.h>
#endif

/* Aus libre (src/tls/openssl/tls.h), dort nicht öffentlich deklariert */
SSL_CTX *tls_ssl_ctx(const struct tls *tls);

enum sfsip_op {
	SFSIP_OP_ADD_UA = 1,
	SFSIP_OP_ANSWER,
	SFSIP_OP_HANGUP,
	SFSIP_OP_MUTE,
	SFSIP_OP_UNMUTE,
	SFSIP_OP_DTMF,
	SFSIP_OP_CONNECT,
	SFSIP_OP_QUIT,
	SFSIP_OP_RESET,
	SFSIP_OP_AUSRC,
	SFSIP_OP_HEADER,
	SFSIP_OP_AUPLAY,
	SFSIP_OP_AUDEFAULT,
};

/* Stabile Ereigniscodes für Rust (unabhängig von enum bevent_ev) */
enum {
	SFSIP_EV_READY = 1,
	SFSIP_EV_ERROR,
	SFSIP_EV_REGISTER_OK,
	SFSIP_EV_REGISTER_FAIL,
	SFSIP_EV_CALL_INCOMING,
	SFSIP_EV_CALL_OUTGOING,
	SFSIP_EV_CALL_RINGING,
	SFSIP_EV_CALL_ESTABLISHED,
	SFSIP_EV_CALL_CLOSED,
	SFSIP_EV_CALL_MENC,
	SFSIP_EV_AUDIO_ERROR,
	SFSIP_EV_CALL_DTMF,
	SFSIP_EV_END_OF_FILE,
	SFSIP_EV_LOG,
};

struct sfsip_event {
	int ev;
	const char *aor;
	const char *call_id;
	const char *peer_uri;
	const char *peer_name;
	const char *text;
	int answer_delay;
	int outgoing;
	/* Nur SFSIP_EV_LOG: 0 Debug, 1 Info, 2 Warnung, 3 Fehler */
	int level;
};

typedef void (sfsip_event_cb)(void *ctx, const struct sfsip_event *e);

struct sfcmd {
	char *a;
	char *b;
};

static struct mqueue *mq;
static sfsip_event_cb *event_cb;
static void *event_ctx;

/* Bestätigte SHA-256-Fingerabdrücke („AA:BB:…“, durch Komma getrennt) */
static char *pins;

/* Call-IDs eingehender Anrufe, die nicht von der Anlage kommen; sie dürfen
 * nicht automatisch angenommen werden. */
#define UNTRUSTED_MAX 8
static char *untrusted[UNTRUSTED_MAX];
static unsigned untrusted_next;

static void untrusted_add(const struct pl *callid)
{
	char **slot = &untrusted[untrusted_next++ % UNTRUSTED_MAX];

	*slot = mem_deref(*slot);
	(void)pl_strdup(slot, callid);
}

static bool untrusted_has(const char *callid)
{
	unsigned i;

	if (!callid)
		return false;
	for (i = 0; i < UNTRUSTED_MAX; i++) {
		if (untrusted[i] && 0 == str_cmp(untrusted[i], callid))
			return true;
	}
	return false;
}

static void untrusted_clear(void)
{
	unsigned i;

	for (i = 0; i < UNTRUSTED_MAX; i++)
		untrusted[i] = mem_deref(untrusted[i]);
}

/* Kommt die Anfrage von der Adresse, bei der das Konto registriert ist?
 * baresip prüft das selbst nur mit `filter_registrar`, das aber auch keine
 * neuen Verbindungen der Anlage mehr annähme. Deshalb hier nur für diese
 * eine Prüfung eingeschaltet. */
static bool from_registrar(const struct ua *ua, const struct sip_msg *msg)
{
	struct config_sip *cfg = &conf_config()->sip;
	uint32_t saved = cfg->reg_filt;
	bool ok;

	cfg->reg_filt |= 1u << msg->tp;
	ok = account_check_origin(ua_account(ua)) &&
		ua_isregistered(ua) && ua_req_check_origin(ua, msg);
	cfg->reg_filt = saved;
	return ok;
}

/* Wie die Prüfung in sf-tls: gilt das Zertifikat nach den Systemzertifikaten
 * (samt Hostname), ist es gut; sonst nur, wenn der Benutzer genau dieses
 * Zertifikat bestätigt hat. */
static int pin_verify(X509_STORE_CTX *ctx, void *arg)
{
	unsigned char md[EVP_MAX_MD_SIZE];
	unsigned int len = 0, i;
	char hex[EVP_MAX_MD_SIZE * 3 + 1];
	const char *p;
	X509 *leaf;
	size_t n;
	(void)arg;

	if (X509_verify_cert(ctx) > 0)
		return 1;

	leaf = X509_STORE_CTX_get0_cert(ctx);
	if (!pins || !leaf || !X509_digest(leaf, EVP_sha256(), md, &len))
		return 0;

	for (i = 0; i < len; i++)
		snprintf(&hex[i * 3], 4, "%02X%s", md[i],
			 i + 1 < len ? ":" : "");
	n = str_len(hex);

	for (p = pins; p && *p; p = strchr(p, ',') ? strchr(p, ',') + 1 : NULL) {
		if (0 == strncmp(p, hex, n) && (p[n] == ',' || p[n] == '\0')) {
			X509_STORE_CTX_set_error(ctx, X509_V_OK);
			return 1;
		}
	}

	return 0;
}

#ifdef _WIN32
/* OpenSSL kennt unter Windows keine Systemzertifikate: die
 * Stammzertifikate aus dem Zertifikatspeicher des Systems übernehmen. */
static void load_windows_roots(SSL_CTX *ctx)
{
	X509_STORE *store = SSL_CTX_get_cert_store(ctx);
	HCERTSTORE sys = CertOpenSystemStoreA(0, "ROOT");
	PCCERT_CONTEXT cert = NULL;

	if (!store || !sys)
		return;

	while ((cert = CertEnumCertificatesInStore(sys, cert)) != NULL) {
		const unsigned char *der = cert->pbCertEncoded;
		X509 *x = d2i_X509(NULL, &der, (long)cert->cbCertEncoded);

		if (x) {
			(void)X509_STORE_add_cert(store, x);
			X509_free(x);
		}
	}

	CertCloseStore(sys, 0);
}
#endif

static void emit(int ev, struct ua *ua, struct call *call, const char *text)
{
	struct sfsip_event e;

	memset(&e, 0, sizeof(e));
	e.ev = ev;
	e.text = text;
	e.answer_delay = -1;
	if (ua)
		e.aor = account_aor(ua_account(ua));
	if (call) {
		e.call_id = call_id(call);
		e.peer_uri = call_peeruri(call);
		e.peer_name = call_peername(call);
		e.answer_delay = call_answer_delay(call);
		e.outgoing = call_is_outgoing(call);
		if (untrusted_has(e.call_id)) {
			call_set_answer_delay(call, -1);
			e.answer_delay = -1;
		}
	}

	if (event_cb)
		event_cb(event_ctx, &e);
}

/* Meldungen von baresip und libre an Rust geben (sonst landen sie auf
 * stdout, das eine Windows-App nicht hat). Kommt aus beliebigen Threads. */
static void emit_log(int level, const char *msg)
{
	struct sfsip_event e;

	memset(&e, 0, sizeof(e));
	e.ev = SFSIP_EV_LOG;
	e.text = msg;
	e.answer_delay = -1;
	e.level = level;
	if (event_cb)
		event_cb(event_ctx, &e);
}

static void log_handler(uint32_t level, const char *msg)
{
	emit_log((int)level, msg);
}

static struct log log_sink = { .h = log_handler };

static void dbg_handler(int level, const char *p, size_t len, void *arg)
{
	char buf[512];
	(void)arg;

	if (len >= sizeof(buf))
		len = sizeof(buf) - 1;
	memcpy(buf, p, len);
	buf[len] = '\0';
	/* libre: DBG_WARNING 4, DBG_ERR 3 und darunter schwerer */
	emit_log(level <= DBG_ERR ? 3 : level <= DBG_WARNING ? 2 : 0, buf);
}

static void bevent_handler(enum bevent_ev ev, struct bevent *event, void *arg)
{
	int code;
	(void)arg;

	/* Eingehende INVITEs muss die Anwendung selbst annehmen (sonst tut es
	 * das menu-Modul, das wir nicht laden). Ob geklingelt oder
	 * abgenommen wird, entscheidet danach Rust. */
	if (ev == BEVENT_SIPSESS_CONN) {
		const struct sip_msg *msg = bevent_get_msg(event);
		struct ua *ua = uag_find_msg(msg);

		/* Automatische Annahme (Click-to-Dial, Durchsage) nur, wenn die
		 * Anlage selbst anruft, sonst könnte jeder im Netz das Mikrofon
		 * öffnen. */
		if (ua && !from_registrar(ua, msg))
			untrusted_add(&msg->callid);
		if (ua && !ua_accept(ua, msg))
			bevent_stop(event);
		return;
	}

	switch (ev) {
	case BEVENT_REGISTER_OK:      code = SFSIP_EV_REGISTER_OK;      break;
	case BEVENT_REGISTER_FAIL:    code = SFSIP_EV_REGISTER_FAIL;    break;
	case BEVENT_CALL_INCOMING:    code = SFSIP_EV_CALL_INCOMING;    break;
	case BEVENT_CALL_OUTGOING:    code = SFSIP_EV_CALL_OUTGOING;    break;
	case BEVENT_CALL_RINGING:     code = SFSIP_EV_CALL_RINGING;     break;
	case BEVENT_CALL_ESTABLISHED: code = SFSIP_EV_CALL_ESTABLISHED; break;
	case BEVENT_CALL_CLOSED:      code = SFSIP_EV_CALL_CLOSED;      break;
	case BEVENT_CALL_MENC:        code = SFSIP_EV_CALL_MENC;        break;
	case BEVENT_AUDIO_ERROR:      code = SFSIP_EV_AUDIO_ERROR;      break;
	case BEVENT_CALL_DTMF_START:  code = SFSIP_EV_CALL_DTMF;        break;
	case BEVENT_END_OF_FILE:      code = SFSIP_EV_END_OF_FILE;      break;
	default:
		return;
	}

	emit(code, bevent_get_ua(event), bevent_get_call(event),
	     bevent_get_text(event));
}

/* Sucht einen Anruf nach SIP-Call-ID. Mit `incoming_only` nur eingehende;
 * das zählt, wenn beide Seiten eines Anrufs im selben Prozess laufen. */
static struct ua *find_ua_for_call(const char *id, bool incoming_only,
				   struct call **callp)
{
	struct le *le;

	for (le = list_head(uag_list()); le; le = le->next) {
		struct ua *ua = le->data;
		struct le *lc;

		for (lc = list_head(ua_calls(ua)); lc; lc = lc->next) {
			struct call *call = lc->data;

			if (incoming_only && call_is_outgoing(call))
				continue;

			if (!id || 0 == str_cmp(call_id(call), id)) {
				*callp = call;
				return ua;
			}
		}
	}

	return NULL;
}

/* "modul,gerät" in die Standardeinstellung kopieren */
static void set_default(char *v, char *mod, size_t mod_sz, char *dev,
			size_t dev_sz)
{
	char *d;

	if (!v)
		return;
	d = strchr(v, ',');
	if (d)
		*d++ = '\0';
	str_ncpy(mod, v, mod_sz);
	str_ncpy(dev, d ? d : "", dev_sz);
}

static void mqueue_handler(int id, void *data, void *arg)
{
	struct sfcmd *c = data;
	struct ua *ua = NULL;
	struct call *call = NULL;
	int err = 0;
	(void)arg;

	switch (id) {

	case SFSIP_OP_ADD_UA:
		err = ua_alloc(&ua, c->a);
		if (!err && account_regint(ua_account(ua)))
			err = ua_register(ua);
		if (err)
			emit(SFSIP_EV_ERROR, ua, NULL, "ua_alloc/register");
		break;

	case SFSIP_OP_ANSWER:
		ua = find_ua_for_call(c->a, true, &call);
		if (ua)
			err = ua_answer(ua, call, VIDMODE_OFF);
		break;

	case SFSIP_OP_HANGUP:
		ua = find_ua_for_call(c->a, false, &call);
		if (ua)
			ua_hangup(ua, call, 0, NULL);
		break;

	case SFSIP_OP_MUTE:
	case SFSIP_OP_UNMUTE:
		ua = find_ua_for_call(c->a, false, &call);
		if (ua)
			audio_mute(call_audio(call), id == SFSIP_OP_MUTE);
		break;

	case SFSIP_OP_DTMF:
		ua = find_ua_for_call(c->a, false, &call);
		if (ua && c->b) {
			const char *p;
			/* Jede Taste einzeln drücken und loslassen, sonst
			 * wird aus "12" bei RFC 4733 ein langer Ton */
			for (p = c->b; *p && !err; p++) {
				err = call_send_digit(call, *p);
				if (!err)
					err = call_send_digit(call, KEYCODE_REL);
			}
		}
		break;

	case SFSIP_OP_AUSRC:
		/* b: "modul,gerät", z. B. "aufile,/tmp/ansage.wav" */
		ua = find_ua_for_call(c->a, false, &call);
		if (ua && c->b) {
			char *dev = strchr(c->b, ',');

			if (dev)
				*dev++ = '\0';
			err = audio_set_source(call_audio(call), c->b, dev);
		}
		break;

	case SFSIP_OP_AUPLAY:
		/* b: "modul,gerät", z. B. "pipewire,bluez_output.XX.1" */
		ua = find_ua_for_call(c->a, false, &call);
		if (ua && c->b) {
			char *dev = strchr(c->b, ',');

			if (dev)
				*dev++ = '\0';
			err = audio_set_player(call_audio(call), c->b, dev);
		}
		break;

	case SFSIP_OP_AUDEFAULT:
		/* a: Wiedergabe, b: Aufnahme, je "modul,gerät" oder NULL; gilt
		 * für Gespräche, die danach beginnen */
		set_default(c->a, conf_config()->audio.play_mod,
			    sizeof(conf_config()->audio.play_mod),
			    conf_config()->audio.play_dev,
			    sizeof(conf_config()->audio.play_dev));
		set_default(c->b, conf_config()->audio.src_mod,
			    sizeof(conf_config()->audio.src_mod),
			    conf_config()->audio.src_dev,
			    sizeof(conf_config()->audio.src_dev));
		break;

	case SFSIP_OP_HEADER:
		/* b: "Name: Wert", für alle weiteren Anfragen des Kontos */
		ua = uag_find_aor(c->a);
		if (ua && c->b && strchr(c->b, ':')) {
			struct pl name, val;
			const char *colon = strchr(c->b, ':');
			name.p = c->b;
			name.l = colon - c->b;
			pl_set_str(&val, colon + 1);
			(void)pl_trim(&val);
			err = ua_add_custom_hdr(ua, &name, &val);
		}
		else
			err = ENOENT;
		break;
	case SFSIP_OP_CONNECT:
		ua = uag_find_aor(c->a);
		if (ua)
			err = ua_connect(ua, &call, NULL, c->b, VIDMODE_OFF);
		else
			err = ENOENT;
		if (err)
			emit(SFSIP_EV_ERROR, ua, NULL, "connect");
		break;

	case SFSIP_OP_RESET:
		/* Nach Standby oder Netzwechsel: SIP-Verbindungen neu aufbauen,
		 * neu registrieren und laufende Gespräche per re-INVITE umziehen. */
		err = uag_reset_transp(true, true);
		break;

	case SFSIP_OP_QUIT:
		ua_stop_all(false);
		re_cancel();
		break;
	}

	if (err && id != SFSIP_OP_ADD_UA && id != SFSIP_OP_CONNECT)
		emit(SFSIP_EV_ERROR, ua, call, "command failed");

	if (c) {
		free(c->a);
		free(c->b);
		free(c);
	}
}

/*
 * Lautstärke ausgleichen (empfangene Seite), siehe rxgain.h. Die Werte
 * setzt Rust jederzeit über sfsip_rxgain(); der Audio-Thread liest sie pro
 * Block. Der Filter ist immer registriert und lässt den Ton unverändert,
 * solange beides aus ist. Er läuft als erster Filter direkt nach dem
 * Decoder (baresip ruft Empfangsfilter in umgekehrter Reihenfolge auf).
 */
static volatile int rx_agc;
static volatile int rx_gain_db;
static volatile int rx_denoise;

void sfsip_rxgain(int agc, int gain_db, int denoise)
{
	rx_denoise = denoise != 0;
	if (gain_db < 0)
		gain_db = 0;
	if (gain_db > 12)
		gain_db = 12;
	rx_agc = agc != 0;
	rx_gain_db = gain_db;
}

struct rxgain_dec {
	struct aufilt_dec_st af; /* Basisklasse, muss zuerst stehen */
	struct rxgain_state st;
};

static void rxgain_destructor(void *arg)
{
	struct rxgain_dec *st = arg;

	list_unlink(&st->af.le);
}

static int rxgain_decupd(struct aufilt_dec_st **stp, void **ctx,
			 const struct aufilt *af, struct aufilt_prm *prm,
			 const struct audio *au)
{
	struct rxgain_dec *st;
	(void)ctx;
	(void)af;
	(void)prm;
	(void)au;

	if (!stp)
		return EINVAL;
	if (*stp)
		return 0;

	st = mem_zalloc(sizeof(*st), rxgain_destructor);
	if (!st)
		return ENOMEM;
	rxgain_init(&st->st);
	*stp = (struct aufilt_dec_st *)st;

	return 0;
}

static int rxgain_decode(struct aufilt_dec_st *ast, struct auframe *af)
{
	struct rxgain_dec *st = (struct rxgain_dec *)ast;
	int agc = rx_agc;
	float extra = (float)rx_gain_db;

	if (!st || !af || !af->sampv || !af->sampc)
		return 0;
	if (!rxgain_active(agc, extra)) {
		rxgain_init(&st->st);
		return 0;
	}

	if (af->fmt == AUFMT_S16LE)
		rxgain_s16(&st->st, agc, extra, af->sampv, af->sampc,
			   af->srate, af->ch);
	else if (af->fmt == AUFMT_FLOAT)
		rxgain_float(&st->st, agc, extra, af->sampv, af->sampc,
			     af->srate, af->ch);

	return 0;
}

static struct aufilt rxgain_filt = {
	.name = "sfrxgain",
	.decupdh = rxgain_decupd,
	.dech = rxgain_decode,
};

/*
 * Rauschunterdrückung (empfangene Seite) mit RNNoise. RNNoise rechnet in
 * Blöcken zu 10 ms bei 48 kHz mono; Gespräche kommen mit 8 oder 16 kHz.
 * Der Filter rechnet deshalb hoch (FIR-Resampler aus libre), sammelt
 * 480er-Blöcke, entrauscht sie und rechnet wieder herunter. Die Ausgabe
 * hat 10 ms Verzögerung (vorab Stille im Puffer), damit jeder Block gleich
 * viele Werte zurückgibt, wie er bekommt. Läuft vor dem Ausgleich, damit
 * der nicht das Rauschen misst. Nur 16 Bit mono; alles andere geht
 * unverändert durch.
 */
#define DN_FRAME 480
#define DN_CAP   (48000 / 5) /* 200 ms bei 48 kHz */

struct rxdenoise_dec {
	struct aufilt_dec_st af; /* Basisklasse, muss zuerst stehen */
	DenoiseState *rnn;
	struct auresamp up, down;
	uint32_t srate;
	bool active;
	int16_t tmp[DN_CAP];
	int16_t in[DN_CAP];      /* hochgerechnet, wartet auf 480 */
	size_t inc;
	int16_t out[DN_CAP];     /* entrauscht, 48 kHz */
	size_t outc;
	float fin[DN_FRAME], fout[DN_FRAME];
};

static void rxdenoise_destructor(void *arg)
{
	struct rxdenoise_dec *st = arg;

	list_unlink(&st->af.le);
	if (st->rnn)
		rnnoise_destroy(st->rnn);
}

static int rxdenoise_decupd(struct aufilt_dec_st **stp, void **ctx,
			    const struct aufilt *af, struct aufilt_prm *prm,
			    const struct audio *au)
{
	struct rxdenoise_dec *st;
	(void)ctx;
	(void)af;
	(void)prm;
	(void)au;

	if (!stp)
		return EINVAL;
	if (*stp)
		return 0;

	st = mem_zalloc(sizeof(*st), rxdenoise_destructor);
	if (!st)
		return ENOMEM;
	auresamp_init(&st->up);
	auresamp_init(&st->down);
	*stp = (struct aufilt_dec_st *)st;

	return 0;
}

/* Für diese Abtastrate vorbereiten; false, wenn sie nicht passt */
static bool rxdenoise_start(struct rxdenoise_dec *st, uint32_t srate)
{
	if (!srate || 48000 % srate)
		return false;
	if (!st->rnn) {
		st->rnn = rnnoise_create(NULL);
		if (!st->rnn)
			return false;
	}
	else {
		rnnoise_init(st->rnn, NULL);
	}
	auresamp_init(&st->up);
	auresamp_init(&st->down);
	if (srate != 48000 &&
	    (auresamp_setup(&st->up, srate, 1, 48000, 1) ||
	     auresamp_setup(&st->down, 48000, 1, srate, 1)))
		return false;
	st->srate = srate;
	st->inc = 0;
	memset(st->out, 0, DN_FRAME * sizeof(int16_t));
	st->outc = DN_FRAME;
	st->active = true;

	return true;
}

static int rxdenoise_decode(struct aufilt_dec_st *ast, struct auframe *af)
{
	struct rxdenoise_dec *st = (struct rxdenoise_dec *)ast;
	int16_t *v;
	size_t n48, ratio, c, i;

	if (!st || !af || !af->sampv || !af->sampc)
		return 0;
	if (!rx_denoise || af->fmt != AUFMT_S16LE || af->ch != 1) {
		st->active = false;
		return 0;
	}
	if ((!st->active || st->srate != af->srate) &&
	    !rxdenoise_start(st, af->srate)) {
		st->active = false;
		return 0;
	}

	v = af->sampv;
	ratio = 48000 / st->srate;
	n48 = af->sampc * ratio;
	if (n48 + st->inc > DN_CAP || n48 + st->outc > DN_CAP)
		return 0; /* ungewöhnlich grosser Block: unverändert */

	/* hochrechnen und anhängen */
	if (ratio == 1) {
		memcpy(st->in + st->inc, v, n48 * sizeof(int16_t));
	}
	else {
		c = DN_CAP - st->inc;
		if (auresamp(&st->up, st->in + st->inc, &c, v, af->sampc))
			return 0;
	}
	st->inc += n48;

	/* volle 10-ms-Blöcke entrauschen */
	while (st->inc >= DN_FRAME) {
		for (i = 0; i < DN_FRAME; i++)
			st->fin[i] = st->in[i];
		rnnoise_process_frame(st->rnn, st->fout, st->fin);
		for (i = 0; i < DN_FRAME; i++) {
			float y = st->fout[i];
			if (y > 32767.0f)
				y = 32767.0f;
			if (y < -32768.0f)
				y = -32768.0f;
			st->out[st->outc + i] = (int16_t)lrintf(y);
		}
		st->outc += DN_FRAME;
		st->inc -= DN_FRAME;
		memmove(st->in, st->in + DN_FRAME, st->inc * sizeof(int16_t));
	}

	/* Es liegt immer genug bereit: 480 vorab plus alles bis auf den Rest
	 * unter 480 im Eingang. Zur Sicherheit trotzdem prüfen. */
	if (st->outc < n48)
		return 0;

	if (ratio == 1) {
		memcpy(v, st->out, n48 * sizeof(int16_t));
	}
	else {
		/* auresamp braucht beim Herunterrechnen Platz für die ganze
		 * Eingabe: über tmp */
		c = DN_CAP;
		if (auresamp(&st->down, st->tmp, &c, st->out, n48) ||
		    c != af->sampc)
			return 0;
		memcpy(v, st->tmp, c * sizeof(int16_t));
	}
	st->outc -= n48;
	memmove(st->out, st->out + n48, st->outc * sizeof(int16_t));

	return 0;
}

static struct aufilt rxdenoise_filt = {
	.name = "sfrxdenoise",
	.decupdh = rxdenoise_decupd,
	.dech = rxdenoise_decode,
};

/* Thread-sicher. Gibt 0 zurück, wenn der Befehl eingereiht wurde. */
int sfsip_cmd(int op, const char *a, const char *b)
{
	struct sfcmd *c;
	int err;

	if (!mq)
		return EAGAIN;

	c = calloc(1, sizeof(*c));
	if (!c)
		return ENOMEM;
	c->a = a ? strdup(a) : NULL;
	c->b = b ? strdup(b) : NULL;

	err = mqueue_push(mq, op, c);
	if (err) {
		free(c->a);
		free(c->b);
		free(c);
	}

	return err;
}

/*
 * Initialisiert baresip mit der Konfiguration in `config` und läuft bis
 * SFSIP_OP_QUIT. Blockiert; auf einem eigenen Thread aufrufen. Pro Prozess
 * nur einmal gleichzeitig.
 */
int sfsip_run(const char *config, const char *software, const char *pinlist,
	      sfsip_event_cb *cb, void *ctx)
{
	int err;

	event_cb = cb;
	event_ctx = ctx;

	err = libre_init();
	if (err)
		goto out;

	if (getenv("SFSIP_DEBUG")) {
		dbg_init(DBG_DEBUG, DBG_NONE);
		log_enable_debug(true);
	}
	else {
		dbg_init(DBG_WARNING, DBG_NONE);
		log_enable_stdout(false);
	}
	dbg_handler_set(dbg_handler, NULL);
	log_register_handler(&log_sink);

	err = conf_configure_buf((const uint8_t *)config, strlen(config));
	if (err)
		goto out;

	re_thread_async_init(4);

	err = baresip_init(conf_config());
	if (err)
		goto out;

	err = ua_init(software, true, true, true);
	if (err)
		goto out;
	err = str_dup(&pins, pinlist ? pinlist : "");
	if (err)
		goto out;
	if (uag_tls() && tls_ssl_ctx(uag_tls())) {
#ifdef _WIN32
		load_windows_roots(tls_ssl_ctx(uag_tls()));
#endif
		SSL_CTX_set_cert_verify_callback(tls_ssl_ctx(uag_tls()),
						 pin_verify, NULL);
	}

	err = conf_modules();
	if (err)
		goto out;

	/* Nach den Modulen, damit er zuletzt in der Liste steht und beim
	 * Empfang als erster läuft */
	aufilt_register(baresip_aufiltl(), &rxgain_filt);
	/* Danach: läuft beim Empfang noch vor dem Ausgleich */
	aufilt_register(baresip_aufiltl(), &rxdenoise_filt);

	err = bevent_register(bevent_handler, NULL);
	if (err)
		goto out;

	err = mqueue_alloc(&mq, mqueue_handler, NULL);
	if (err)
		goto out;

	emit(SFSIP_EV_READY, NULL, NULL, NULL);

	err = re_main(NULL);

 out:
	if (err)
		emit(SFSIP_EV_ERROR, NULL, NULL, "init");

	mq = mem_deref(mq);
	aufilt_unregister(&rxgain_filt);
	aufilt_unregister(&rxdenoise_filt);
	bevent_unregister(bevent_handler);
	ua_stop_all(true);
	ua_close();
	module_app_unload();
	conf_close();
	baresip_close();
	mod_close();
	re_thread_async_close();
	libre_close();
	log_unregister_handler(&log_sink);
	dbg_handler_set(NULL, NULL);

	event_cb = NULL;
	event_ctx = NULL;

	return err;
}
