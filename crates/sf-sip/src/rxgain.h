/*
 * Lautstärke ausgleichen für die empfangene Seite (Gegenüber).
 *
 * Eigener, kleiner Regler ohne fremden Code, damit keine weitere Lizenz
 * dazukommt. Ablauf pro Block (meist 20 ms):
 *
 *  1. Automatik (AGC): Der Sprachpegel wird aus dem RMS-Wert der Blöcke
 *     geschätzt, die lauter als die Ruheschwelle sind (Pausen und Rauschen
 *     zählen nicht). Die Verstärkung strebt den Zielpegel an, steigt langsam
 *     (10 dB/s) und sinkt schnell (30 dB/s). Grenzen: -6 dB bis +18 dB.
 *  2. Fester Zusatzpegel (0 bis +12 dB) obendrauf.
 *  3. Begrenzer: Die Spitze des Blocks bleibt unter -1 dBFS; was trotzdem
 *     darüber liegt, wird weich gekappt. So übersteuert nichts.
 *
 * Die Verstärkung wird innerhalb des Blocks linear übergeblendet, damit
 * keine Knackser entstehen. Rein rechnerisch, ohne baresip: lässt sich
 * allein übersetzen und testen.
 */

#ifndef SFSIP_RXGAIN_H
#define SFSIP_RXGAIN_H

#include <math.h>
#include <stddef.h>
#include <stdint.h>

#define RXG_TARGET_DB    -20.0f /* Zielpegel Sprache (RMS, dBFS) */
#define RXG_GATE_DB      -50.0f /* darunter: Pause/Rauschen, nicht messen */
#define RXG_MIN_DB        -6.0f
#define RXG_MAX_DB        18.0f
#define RXG_UP_DB_S       10.0f
#define RXG_DOWN_DB_S     30.0f
#define RXG_CEIL           0.89f /* -1 dBFS */

struct rxgain_state {
	float level_db;  /* geschätzter Sprachpegel */
	float agc_db;    /* aktuelle Automatik-Verstärkung */
	float gain;      /* zuletzt angewendeter Faktor (Ende des Blocks) */
};

static inline void rxgain_init(struct rxgain_state *st)
{
	st->level_db = RXG_TARGET_DB;
	st->agc_db = 0.0f;
	st->gain = 1.0f;
}

static inline float rxg_db2lin(float db)
{
	return powf(10.0f, db / 20.0f);
}

/* Weiche Kappung oberhalb von 0.9 (Werte normiert auf ±1) */
static inline float rxg_softclip(float x)
{
	const float k = 0.9f;
	float a = fabsf(x);
	if (a <= k)
		return x;
	a = k + (1.0f - k) * tanhf((a - k) / (1.0f - k));
	return x < 0 ? -a : a;
}

/*
 * Berechnet den Faktor für das Ende dieses Blocks. `sum2` = Summe der
 * Quadrate, `peak` = grösster Betrag (beides normiert auf ±1), `n` Werte,
 * `secs` Dauer des Blocks.
 */
static inline float rxgain_next(struct rxgain_state *st, int agc,
				 float extra_db, double sum2, float peak,
				 size_t n, float secs)
{
	float g_db = extra_db;
	float g;

	if (agc) {
		float rms = n ? (float)sqrt(sum2 / (double)n) : 0.0f;
		float rms_db = rms > 1e-9f ? 20.0f * log10f(rms) : -120.0f;
		float want;

		if (rms_db > RXG_GATE_DB) {
			/* steigt schnell (~100 ms), fällt langsam (~1 s) */
			float tau = rms_db > st->level_db ? 0.1f : 1.0f;
			float a = secs / (tau + secs);
			st->level_db += a * (rms_db - st->level_db);

			want = RXG_TARGET_DB - st->level_db;
			if (want < RXG_MIN_DB)
				want = RXG_MIN_DB;
			if (want > RXG_MAX_DB)
				want = RXG_MAX_DB;

			if (want > st->agc_db) {
				st->agc_db += RXG_UP_DB_S * secs;
				if (st->agc_db > want)
					st->agc_db = want;
			}
			else {
				st->agc_db -= RXG_DOWN_DB_S * secs;
				if (st->agc_db < want)
					st->agc_db = want;
			}
		}
		/* In Pausen bleibt die Verstärkung stehen: Rauschen wird nicht
		 * hochgezogen, und das nächste Wort kommt gleich laut. */
		g_db += st->agc_db;
	}

	g = rxg_db2lin(g_db);
	if (peak * g > RXG_CEIL)
		g = RXG_CEIL / peak;

	return g;
}

static inline int rxgain_active(int agc, float extra_db)
{
	return agc || extra_db != 0.0f;
}

/* 16-Bit-Werte, `ch` Kanäle verschränkt */
static inline void rxgain_s16(struct rxgain_state *st, int agc,
			      float extra_db, int16_t *v, size_t sampc,
			      uint32_t srate, uint8_t ch)
{
	double sum2 = 0;
	float peak = 0, g0, g1, step;
	size_t i;

	if (!sampc || !srate || !ch)
		return;

	for (i = 0; i < sampc; i++) {
		float x = v[i] / 32768.0f;
		float a = fabsf(x);
		sum2 += (double)x * x;
		if (a > peak)
			peak = a;
	}

	g0 = st->gain;
	g1 = rxgain_next(st, agc, extra_db, sum2, peak, sampc,
			 (float)sampc / ch / srate);
	/* Würde der Block schon am Anfang übersteuern, gleich leiser */
	if (peak * g0 > RXG_CEIL)
		g0 = g1;
	step = (g1 - g0) / (float)sampc;

	for (i = 0; i < sampc; i++) {
		float y = rxg_softclip(v[i] / 32768.0f * (g0 + step * i));
		long s = lrintf(y * 32767.0f);
		if (s > 32767)
			s = 32767;
		if (s < -32768)
			s = -32768;
		v[i] = (int16_t)s;
	}

	st->gain = g1;
}

/* Gleitkommawerte (±1) */
static inline void rxgain_float(struct rxgain_state *st, int agc,
				float extra_db, float *v, size_t sampc,
				uint32_t srate, uint8_t ch)
{
	double sum2 = 0;
	float peak = 0, g0, g1, step;
	size_t i;

	if (!sampc || !srate || !ch)
		return;

	for (i = 0; i < sampc; i++) {
		float a = fabsf(v[i]);
		sum2 += (double)v[i] * v[i];
		if (a > peak)
			peak = a;
	}

	g0 = st->gain;
	g1 = rxgain_next(st, agc, extra_db, sum2, peak, sampc,
			 (float)sampc / ch / srate);
	/* Würde der Block schon am Anfang übersteuern, gleich leiser */
	if (peak * g0 > RXG_CEIL)
		g0 = g1;
	step = (g1 - g0) / (float)sampc;

	for (i = 0; i < sampc; i++)
		v[i] = rxg_softclip(v[i] * (g0 + step * i));

	st->gain = g1;
}

#endif
