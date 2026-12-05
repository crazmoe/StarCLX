//! Softphone auf Basis von libbaresip.
//!
//! Das Softphone ist bewusst dumm: Es registriert sich, nimmt Anrufe an,
//! legt auf, schaltet stumm und sendet DTMF. Anrufe starten, halten und
//! übergeben läuft über die OneHub-API; die Anlage ruft dafür das Softphone
//! an.
//!
//! baresip ist ein Prozess-Singleton und läuft auf einem eigenen Thread.
//! Befehle gehen über eine Warteschlange dorthin, Ereignisse kommen über
//! einen tokio-Kanal zurück.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use tokio::sync::mpsc;

mod ffi {
    use super::*;

    pub const OP_ADD_UA: c_int = 1;
    pub const OP_ANSWER: c_int = 2;
    pub const OP_HANGUP: c_int = 3;
    pub const OP_MUTE: c_int = 4;
    pub const OP_UNMUTE: c_int = 5;
    pub const OP_DTMF: c_int = 6;
    pub const OP_CONNECT: c_int = 7;
    pub const OP_QUIT: c_int = 8;
    pub const OP_RESET: c_int = 9;
    pub const OP_AUSRC: c_int = 10;
    pub const OP_HEADER: c_int = 11;
    pub const OP_AUPLAY: c_int = 12;
    pub const OP_AUDEFAULT: c_int = 13;

    pub const EV_READY: c_int = 1;
    pub const EV_ERROR: c_int = 2;
    pub const EV_REGISTER_OK: c_int = 3;
    pub const EV_REGISTER_FAIL: c_int = 4;
    pub const EV_CALL_INCOMING: c_int = 5;
    pub const EV_CALL_OUTGOING: c_int = 6;
    pub const EV_CALL_RINGING: c_int = 7;
    pub const EV_CALL_ESTABLISHED: c_int = 8;
    pub const EV_CALL_CLOSED: c_int = 9;
    pub const EV_CALL_MENC: c_int = 10;
    pub const EV_AUDIO_ERROR: c_int = 11;
    pub const EV_CALL_DTMF: c_int = 12;
    pub const EV_END_OF_FILE: c_int = 13;
    pub const EV_LOG: c_int = 14;

    #[repr(C)]
    pub struct Event {
        pub ev: c_int,
        pub aor: *const c_char,
        pub call_id: *const c_char,
        pub peer_uri: *const c_char,
        pub peer_name: *const c_char,
        pub text: *const c_char,
        pub answer_delay: c_int,
        pub outgoing: c_int,
        /// Nur `EV_LOG`: 0 Debug, 1 Info, 2 Warnung, 3 Fehler
        pub level: c_int,
    }

    pub type EventCb = unsafe extern "C" fn(ctx: *mut c_void, e: *const Event);

    unsafe extern "C" {
        pub fn sfsip_run(
            config: *const c_char,
            software: *const c_char,
            pins: *const c_char,
            cb: EventCb,
            ctx: *mut c_void,
        ) -> c_int;
        pub fn sfsip_cmd(op: c_int, a: *const c_char, b: *const c_char) -> c_int;
        pub fn sfsip_rxgain(agc: c_int, gain_db: c_int, denoise: c_int);
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Softphone läuft bereits in diesem Prozess")]
    AlreadyRunning,
    #[error("Softphone konnte nicht starten")]
    StartFailed,
    #[error("Softphone läuft nicht")]
    NotRunning,
    #[error("ungültiger Wert: {0}")]
    InvalidValue(String),
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallInfo {
    pub call_id: String,
    pub peer_uri: String,
    pub peer_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SipEvent {
    Registered {
        aor: String,
    },
    RegisterFailed {
        aor: String,
        reason: String,
    },
    /// Eingehender Anruf. `auto_answer` ist gesetzt, wenn die Anlage per
    /// Call-Info/Alert-Info um automatische Annahme bittet. Kommt der Anruf
    /// nicht von der Adresse, bei der das Konto registriert ist, bleibt es
    /// `false`: sonst könnte jeder im Netz das Mikrofon öffnen.
    Incoming {
        call: CallInfo,
        auto_answer: bool,
    },
    Outgoing {
        call: CallInfo,
    },
    Ringing {
        call_id: String,
    },
    Established {
        call_id: String,
    },
    Closed {
        call_id: String,
        reason: String,
    },
    /// Medienverschlüsselung ausgehandelt, z. B. "0,audio,AES_CM_128_HMAC_SHA1_80".
    MediaEncryption {
        call_id: String,
        info: String,
    },
    AudioError {
        info: String,
    },
    /// Taste vom Gegenüber empfangen (RTP-Event oder SIP INFO)
    Dtmf {
        call_id: String,
        key: char,
    },
    /// Die Audioquelle `aufile` ist am Dateiende angekommen.
    EndOfFile {
        call_id: String,
    },
    Error {
        context: String,
    },
}

/// Audiomodul von baresip für Lautsprecher und Mikrofon; Gerät dahinter
/// mit Komma, z. B. `wasapi,{0.0.0.00000000}.{…}`.
#[cfg(windows)]
pub const AUDIO_DRIVER: &str = "wasapi";
#[cfg(not(windows))]
pub const AUDIO_DRIVER: &str = "pipewire";

/// Modul und Gerät für baresip. Ohne Gerät nimmt PipeWire das Standardgerät;
/// das wasapi-Modul braucht dafür ausdrücklich `default` (sonst schlägt
/// `GetDevice("")` fehl und es bleibt still).
pub fn audio_device(module: &str, device: &str) -> String {
    match device {
        "" if module == "wasapi" => format!("{module},default"),
        "" => module.to_owned(),
        _ => format!("{module},{device}"),
    }
}

/// Ton des Gegenübers aufbereiten (Filter in `shim.c`): `denoise`
/// unterdrückt Rauschen (RNNoise), `agc` hebt leise Gegenüber automatisch
/// an und dämpft laute (`rxgain.h`), `gain_db` (0 bis 12) kommt fest dazu.
/// Ein Begrenzer verhindert Übersteuern. Gilt sofort, auch im laufenden
/// Gespräch; das eigene Mikrofon bleibt unverändert.
pub fn set_receive_audio(denoise: bool, agc: bool, gain_db: u8) {
    // SAFETY: setzt nur ganzzahlige Werte, von jedem Thread erlaubt
    unsafe { ffi::sfsip_rxgain(agc.into(), gain_db.min(12).into(), denoise.into()) };
}

/// In libbaresip einkompilierte Module, die geladen werden
#[cfg(windows)]
const MODULES: &[&str] = &[
    "g711", "libg722", "srtp", "auconv", "auresamp", "stun", "netroam", "wasapi", "ausine",
    "aubridge", "aufile",
];
#[cfg(not(windows))]
const MODULES: &[&str] = &[
    "g711", "libg722", "srtp", "auconv", "auresamp", "stun", "netroam", "pipewire", "pulse",
    "alsa", "ausine", "aubridge", "aufile",
];

/// Allgemeine Einstellungen des Softphones.
#[derive(Debug, Clone)]
pub struct Config {
    /// z. B. `wasapi` oder `pipewire`, optional mit Gerät: `alsa,default`.
    pub audio_player: String,
    pub audio_source: String,
    /// Feste lokale SIP-Adresse, sonst wählt baresip freie Ports.
    pub sip_listen: Option<String>,
    /// TLS-Zertifikat der Anlage prüfen.
    pub verify_server: bool,
    /// Zusätzliche CA-Zertifikate (PEM). Unter Windows gelten ohnehin die
    /// Stammzertifikate des Systems; der Pfad darf keine Leerzeichen haben.
    pub ca_file: Option<String>,
    /// SHA-256-Fingerabdrücke (`AA:BB:…`) von Zertifikaten, die gelten,
    /// obwohl sie die normale Prüfung nicht bestehen (vom Benutzer bestätigt).
    pub trusted_fingerprints: Vec<String>,
    /// Weitere baresip-Konfigurationszeilen (für Tests und Sonderfälle).
    pub extra: String,
    /// Tastentöne im Gespräch selbst per SIP senden (in dieser Art). `None`
    /// überlässt das der Anlage (gRPC SendDtmf). Die spielt sie selbst auf
    /// die Kanäle des Gesprächs; ein IVR-Modul auf derselben Anlage erkennt
    /// sie so nicht.
    pub dtmf: Option<DtmfMode>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            audio_player: audio_device(AUDIO_DRIVER, ""),
            audio_source: audio_device(AUDIO_DRIVER, ""),
            sip_listen: None,
            verify_server: true,
            ca_file: (!cfg!(windows)).then(|| "/etc/ssl/certs/ca-certificates.crt".into()),
            trusted_fingerprints: Vec::new(),
            extra: String::new(),
            dtmf: Some(DtmfMode::Rtp),
        }
    }
}

impl Config {
    fn render(&self) -> String {
        let mut c = String::new();
        if let Some(l) = &self.sip_listen {
            c += &format!("sip_listen {l}\n");
        }
        // Namen der Anlage löst das Betriebssystem auf (getaddrinfo) statt
        // baresips eigener DNS-Client. Der fragt unter Windows nur die
        // Server der Netzwerkkarte und findet manche Namen nicht (VPN,
        // Hosts-Datei, CNAME-Ketten); die Registrierung scheitert dann mit
        // „destination address required“.
        c += "dns_getaddrinfo yes\n";
        c += &format!(
            "sip_verify_server {}\n",
            if self.verify_server { "yes" } else { "no" }
        );
        if let Some(ca) = &self.ca_file {
            c += &format!("sip_cafile {ca}\n");
        }
        c += &format!("audio_player {}\n", self.audio_player);
        c += &format!("audio_source {}\n", self.audio_source);
        c += &format!("audio_alert {}\n", self.audio_player);
        c += "call_max_calls 4\n";
        for m in MODULES {
            c += &format!("module {m}.so\n");
        }
        c += &self.extra;
        c
    }
}

/// SIP-Zugang, wie ihn `SipDeviceService.RegisterSipDevice` liefert.
#[derive(Clone)]
pub struct Account {
    pub user: String,
    pub password: String,
    pub host: String,
    pub port: u16,
    /// Registrierungsintervall in Sekunden; 0 = nicht registrieren.
    pub register_interval: u32,
    /// Bereits aufgelöste Adresse der Anlage. baresip schickt dann alles
    /// dorthin und fragt kein DNS; dessen eigener Resolver findet unter
    /// Windows manche Namen nicht, die das System auflöst.
    pub outbound: Option<SocketAddr>,
    /// Wie Tastentöne ans Gegenüber gehen
    pub dtmf: DtmfMode,
}

/// Übertragungsart für Tastentöne (DTMF)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DtmfMode {
    /// RTP-Events nach RFC 4733 (früher RFC 2833)
    #[default]
    Rtp,
    /// SIP INFO (`application/dtmf-relay`)
    Info,
    /// RFC 4733, wenn das Gegenüber es anbietet, sonst SIP INFO
    Auto,
}

impl DtmfMode {
    /// Wert aus den Einstellungen: `rtp`, `info` oder `auto`
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "rtp" => Some(Self::Rtp),
            "info" => Some(Self::Info),
            "auto" => Some(Self::Auto),
            _ => None,
        }
    }

    fn param(self) -> &'static str {
        match self {
            Self::Rtp => "rtpevent",
            Self::Info => "info",
            Self::Auto => "auto",
        }
    }
}

impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Account")
            .field("user", &self.user)
            .field("password", &"***")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("register_interval", &self.register_interval)
            .field("outbound", &self.outbound)
            .field("dtmf", &self.dtmf)
            .finish()
    }
}

impl Account {
    /// baresip-Kontozeile: TLS, SRTP Pflicht (die Anlage verlangt SDES),
    /// manuelle Annahme (die Entscheidung trifft der Aufrufer).
    pub fn to_aor(&self) -> Result<String> {
        for (name, value) in [
            ("user", &self.user),
            ("password", &self.password),
            ("host", &self.host),
        ] {
            if value.is_empty() || value.contains([';', '"', '<', '>', '\n', '\r', ' ']) {
                return Err(Error::InvalidValue(name.into()));
            }
        }
        let outbound = self
            .outbound
            .map(|a| format!(";outbound=\"sip:{a};transport=tls\""))
            .unwrap_or_default();
        // G.722 mit Abtastrate: baresip nimmt ohne Angabe 8000 an und findet
        // den Codec (registriert mit 16000) dann nicht
        Ok(format!(
            "<sip:{user}@{host}:{port};transport=tls>;auth_pass={pw};mediaenc=srtp-mand;\
             regint={regint};answermode=manual;audio_codecs=G722/16000/1,PCMA,PCMU;\
             dtmfmode={dtmf}{outbound}",
            user = self.user,
            host = self.host,
            port = self.port,
            pw = self.password,
            regint = self.register_interval,
            dtmf = self.dtmf.param(),
        ))
    }
}

static RUNNING: AtomicBool = AtomicBool::new(false);

struct Ctx {
    events: mpsc::UnboundedSender<SipEvent>,
    ready: std::sync::mpsc::SyncSender<bool>,
}

fn opt_str(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        // SAFETY: baresip übergibt nullterminierte Zeichenketten, die für
        // die Dauer des Callbacks gültig sind.
        unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
    }
}

unsafe extern "C" fn on_event(ctx: *mut c_void, e: *const ffi::Event) {
    // SAFETY: ctx ist der Box<Ctx>-Zeiger aus `Softphone::start`, der bis
    // nach dem Ende von sfsip_run lebt; e ist für diesen Aufruf gültig.
    let (ctx, e) = unsafe { (&*(ctx as *const Ctx), &*e) };
    let call = || CallInfo {
        call_id: opt_str(e.call_id),
        peer_uri: opt_str(e.peer_uri),
        peer_name: opt_str(e.peer_name),
    };
    let event = match e.ev {
        ffi::EV_LOG => {
            log_line(e.level, &opt_str(e.text));
            return;
        }
        ffi::EV_READY => {
            let _ = ctx.ready.try_send(true);
            return;
        }
        ffi::EV_ERROR => {
            let context = opt_str(e.text);
            if context == "init" {
                let _ = ctx.ready.try_send(false);
            }
            SipEvent::Error { context }
        }
        ffi::EV_REGISTER_OK => SipEvent::Registered {
            aor: opt_str(e.aor),
        },
        ffi::EV_REGISTER_FAIL => SipEvent::RegisterFailed {
            aor: opt_str(e.aor),
            reason: opt_str(e.text),
        },
        ffi::EV_CALL_INCOMING => SipEvent::Incoming {
            call: call(),
            auto_answer: e.answer_delay >= 0,
        },
        ffi::EV_CALL_OUTGOING => SipEvent::Outgoing { call: call() },
        ffi::EV_CALL_RINGING => SipEvent::Ringing {
            call_id: opt_str(e.call_id),
        },
        ffi::EV_CALL_ESTABLISHED => SipEvent::Established {
            call_id: opt_str(e.call_id),
        },
        ffi::EV_CALL_CLOSED => SipEvent::Closed {
            call_id: opt_str(e.call_id),
            reason: opt_str(e.text),
        },
        ffi::EV_CALL_MENC => SipEvent::MediaEncryption {
            call_id: opt_str(e.call_id),
            info: opt_str(e.text),
        },
        ffi::EV_AUDIO_ERROR => SipEvent::AudioError {
            info: opt_str(e.text),
        },
        ffi::EV_CALL_DTMF => match opt_str(e.text).chars().next() {
            Some(key) => SipEvent::Dtmf {
                call_id: opt_str(e.call_id),
                key,
            },
            None => return,
        },
        ffi::EV_END_OF_FILE => SipEvent::EndOfFile {
            call_id: opt_str(e.call_id),
        },
        _ => return,
    };
    let _ = ctx.events.send(event);
}

/// Meldung von baresip bzw. libre ins Protokoll; Debug und Info nur im
/// ausführlichen Protokoll.
fn log_line(level: c_int, msg: &str) {
    let msg = msg.trim_end();
    if msg.is_empty() {
        return;
    }
    match level {
        3 => tracing::warn!(target: "sf_sip::baresip", "Fehler: {msg}"),
        2 => tracing::warn!(target: "sf_sip::baresip", "{msg}"),
        _ => tracing::debug!(target: "sf_sip::baresip", "{msg}"),
    }
}

/// Laufendes Softphone. Beim Drop wird baresip beendet.
pub struct Softphone {
    thread: Option<JoinHandle<()>>,
}

impl Softphone {
    /// Startet baresip auf einem eigenen Thread und wartet, bis es bereit ist.
    pub fn start(
        config: &Config,
        software: &str,
    ) -> Result<(Self, mpsc::UnboundedReceiver<SipEvent>)> {
        if RUNNING.swap(true, Ordering::SeqCst) {
            return Err(Error::AlreadyRunning);
        }
        let pins = config
            .trusted_fingerprints
            .iter()
            .map(|f| f.trim().to_ascii_uppercase())
            .collect::<Vec<_>>()
            .join(",");
        let pins = CString::new(pins).map_err(|_| Error::InvalidValue("pins".into()))?;
        let config =
            CString::new(config.render()).map_err(|_| Error::InvalidValue("config".into()))?;
        let software =
            CString::new(software).map_err(|_| Error::InvalidValue("software".into()))?;
        let (tx, rx) = mpsc::unbounded_channel();
        let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel(1);
        let ctx = Box::new(Ctx {
            events: tx,
            ready: ready_tx,
        });

        let thread = std::thread::Builder::new()
            .name("baresip".into())
            .spawn(move || {
                let ctx = Box::into_raw(ctx);
                // SAFETY: Zeiger bleiben gültig, bis sfsip_run zurückkehrt;
                // danach ruft baresip den Callback nicht mehr auf.
                let err = unsafe {
                    ffi::sfsip_run(
                        config.as_ptr(),
                        software.as_ptr(),
                        pins.as_ptr(),
                        on_event,
                        ctx.cast(),
                    )
                };
                if err != 0 {
                    tracing::warn!(err, "baresip beendet mit Fehler");
                }
                // SAFETY: stammt aus Box::into_raw oben.
                drop(unsafe { Box::from_raw(ctx) });
                RUNNING.store(false, Ordering::SeqCst);
            })
            .map_err(|_| Error::StartFailed)?;

        match ready_rx.recv_timeout(Duration::from_secs(10)) {
            Ok(true) => Ok((
                Self {
                    thread: Some(thread),
                },
                rx,
            )),
            _ => {
                let _ = thread.join();
                Err(Error::StartFailed)
            }
        }
    }

    fn cmd(&self, op: c_int, a: Option<&str>, b: Option<&str>) -> Result<()> {
        let a = a
            .map(CString::new)
            .transpose()
            .map_err(|_| Error::InvalidValue("arg".into()))?;
        let b = b
            .map(CString::new)
            .transpose()
            .map_err(|_| Error::InvalidValue("arg".into()))?;
        let ptr = |s: &Option<CString>| s.as_ref().map_or(std::ptr::null(), |s| s.as_ptr());
        // SAFETY: sfsip_cmd kopiert die Zeichenketten.
        match unsafe { ffi::sfsip_cmd(op, ptr(&a), ptr(&b)) } {
            0 => Ok(()),
            _ => Err(Error::NotRunning),
        }
    }

    /// Legt ein Konto an und registriert es (falls `register_interval` > 0).
    pub fn add_account(&self, account: &Account) -> Result<()> {
        self.add_aor(&account.to_aor()?)
    }

    /// Konto aus einer rohen baresip-Kontozeile (für Tests und Sonderfälle).
    pub fn add_aor(&self, aor: &str) -> Result<()> {
        self.cmd(ffi::OP_ADD_UA, Some(aor), None)
    }

    pub fn answer(&self, call_id: &str) -> Result<()> {
        self.cmd(ffi::OP_ANSWER, Some(call_id), None)
    }

    /// Legt den Anruf auf; ohne ID den ersten gefundenen.
    pub fn hangup(&self, call_id: Option<&str>) -> Result<()> {
        self.cmd(ffi::OP_HANGUP, call_id, None)
    }

    pub fn set_mute(&self, call_id: &str, muted: bool) -> Result<()> {
        self.cmd(
            if muted { ffi::OP_MUTE } else { ffi::OP_UNMUTE },
            Some(call_id),
            None,
        )
    }

    pub fn send_dtmf(&self, call_id: &str, digits: &str) -> Result<()> {
        if !digits
            .chars()
            .all(|c| c.is_ascii_digit() || "*#ABCD".contains(c))
        {
            return Err(Error::InvalidValue("dtmf".into()));
        }
        self.cmd(ffi::OP_DTMF, Some(call_id), Some(digits))
    }

    /// Wechselt die Audioquelle eines laufenden Anrufs, z. B. `aufile` mit
    /// einer WAV-Datei als Gerät. Die Datei muss zur Quellrate passen
    /// (siehe `ausrc_srate` in [`Config::extra`]).
    pub fn set_source(&self, call_id: &str, module: &str, device: &str) -> Result<()> {
        if module.contains(',') {
            return Err(Error::InvalidValue("module".into()));
        }
        self.cmd(
            ffi::OP_AUSRC,
            Some(call_id),
            Some(&audio_device(module, device)),
        )
    }

    /// Wechselt das Wiedergabegerät eines laufenden Anrufs, z. B. auf ein
    /// Bluetooth-Headset nach dem Wechsel ins Telefonie-Profil.
    pub fn set_player(&self, call_id: &str, module: &str, device: &str) -> Result<()> {
        if module.contains(',') {
            return Err(Error::InvalidValue("module".into()));
        }
        self.cmd(
            ffi::OP_AUPLAY,
            Some(call_id),
            Some(&audio_device(module, device)),
        )
    }

    /// Geräte für Gespräche, die danach beginnen (`None`: unverändert)
    pub fn set_default_audio(
        &self,
        module: &str,
        player: Option<&str>,
        source: Option<&str>,
    ) -> Result<()> {
        if module.contains(',') {
            return Err(Error::InvalidValue("module".into()));
        }
        let player = player.map(|d| audio_device(module, d));
        let source = source.map(|d| audio_device(module, d));
        self.cmd(ffi::OP_AUDEFAULT, player.as_deref(), source.as_deref())
    }

    /// Baut nach Standby oder Netzwechsel die SIP-Verbindungen neu auf und
    /// registriert alle Konten neu.
    pub fn reset(&self) -> Result<()> {
        self.cmd(ffi::OP_RESET, None, None)
    }

    /// Zusätzlicher Header in allen weiteren Anfragen eines Kontos (für Tests).
    pub fn add_header(&self, aor: &str, name: &str, value: &str) -> Result<()> {
        if name.is_empty() || name.contains([':', '\r', '\n']) || value.contains(['\r', '\n']) {
            return Err(Error::InvalidValue("header".into()));
        }
        self.cmd(ffi::OP_HEADER, Some(aor), Some(&format!("{name}: {value}")))
    }

    /// Direkter SIP-Anruf von einem Konto aus. Im Client normalerweise nicht
    /// nötig (Anrufe startet die Anlage), aber für Tests praktisch.
    pub fn connect(&self, from_aor: &str, uri: &str) -> Result<()> {
        self.cmd(ffi::OP_CONNECT, Some(from_aor), Some(uri))
    }
}

impl Drop for Softphone {
    fn drop(&mut self) {
        let _ = self.cmd(ffi::OP_QUIT, None, None);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_resolves_names_via_system() {
        let c = Config::default().render();
        assert!(c.contains("dns_getaddrinfo yes\n"));
    }

    #[test]
    fn wasapi_needs_explicit_default() {
        assert_eq!(audio_device("wasapi", ""), "wasapi,default");
        assert_eq!(
            audio_device("wasapi", "{0.0.0.1}.{x}"),
            "wasapi,{0.0.0.1}.{x}"
        );
        assert_eq!(audio_device("pipewire", ""), "pipewire");
        assert_eq!(audio_device("pipewire", "usb"), "pipewire,usb");
    }

    #[test]
    fn aor_uses_tls_and_mandatory_srtp() {
        let acc = Account {
            user: "1004.WinClient".into(),
            password: "geheim".into(),
            host: "pbx.example.com".into(),
            port: 5061,
            register_interval: 3600,
            outbound: None,
            dtmf: DtmfMode::default(),
        };
        let aor = acc.to_aor().unwrap();
        assert!(aor.starts_with("<sip:1004.WinClient@pbx.example.com:5061;transport=tls>"));
        assert!(aor.contains(";mediaenc=srtp-mand"));
        assert!(aor.contains(";answermode=manual"));
        assert!(aor.contains(";dtmfmode=rtpevent"));
        let info = Account {
            dtmf: DtmfMode::Info,
            ..acc
        };
        assert!(info.to_aor().unwrap().contains(";dtmfmode=info"));
    }

    #[test]
    fn dtmf_mode_from_settings() {
        assert_eq!(DtmfMode::parse("rtp"), Some(DtmfMode::Rtp));
        assert_eq!(DtmfMode::parse("info"), Some(DtmfMode::Info));
        assert_eq!(DtmfMode::parse("auto"), Some(DtmfMode::Auto));
        assert_eq!(DtmfMode::parse("pbx"), None);
    }

    #[test]
    fn aor_rejects_parameter_injection() {
        let acc = Account {
            user: "u".into(),
            password: "x;answermode=auto".into(),
            host: "h".into(),
            port: 5061,
            register_interval: 0,
            outbound: None,
            dtmf: DtmfMode::Info,
        };
        assert!(acc.to_aor().is_err());
    }

    #[test]
    fn aor_with_resolved_outbound_proxy() {
        let acc = Account {
            user: "1004.WinClient".into(),
            password: "geheim".into(),
            host: "pbx.example.com".into(),
            port: 5061,
            register_interval: 3600,
            outbound: Some("192.0.2.7:5061".parse().unwrap()),
            dtmf: DtmfMode::Rtp,
        };
        let aor = acc.to_aor().unwrap();
        assert!(aor.starts_with("<sip:1004.WinClient@pbx.example.com:5061;transport=tls>"));
        assert!(aor.ends_with(";outbound=\"sip:192.0.2.7:5061;transport=tls\""));
        let v6 = Account {
            outbound: Some("[2001:db8::1]:5061".parse().unwrap()),
            ..acc
        };
        assert!(v6.to_aor().unwrap().contains("sip:[2001:db8::1]:5061;"));
    }
}
