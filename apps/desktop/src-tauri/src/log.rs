//! Protokoll für Fehlerberichte: wie bisher auf stderr (Filter aus
//! `RUST_LOG`), dazu immer eine Datei im Log-Ordner der App, die man in den
//! Einstellungen speichern und uns schicken kann. Die Datei wechselt bei
//! [`MAX_SIZE`]; die vorige bleibt als `starclx.1.log` erhalten.
//!
//! Bis der Log-Ordner feststeht (Tauri-Setup), sammelt ein Puffer die
//! Meldungen, damit auch Fehler beim Start in der Datei landen.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

use tauri::{AppHandle, Manager};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer, fmt, reload};

use crate::i18n::t;

const FILE: &str = "starclx.log";
/// Erste Meldung jeder Sitzung (siehe [`open`])
const STARTED: &str = "StarCLX gestartet";
const PREVIOUS: &str = "starclx.1.log";
const MAX_SIZE: u64 = 5 * 1024 * 1024;
/// Obergrenze für den Puffer bis zum Öffnen der Datei
const EARLY_MAX: usize = 256 * 1024;

const NORMAL: &str = "info";
/// Ausführlich: eigene Crates mit Anruf- und Verbindungsdetails
const VERBOSE: &str = "info,starclx_lib=debug,sf_core=debug,sf_onehub=debug,sf_auth=debug,\
                       sf_chat=debug,sf_sip=debug,sf_audio=debug,sf_busylight=debug,sf_headset=trace";

enum Sink {
    Early(Vec<u8>),
    File { dir: PathBuf, file: File, size: u64 },
    Off,
}

static SINK: Mutex<Sink> = Mutex::new(Sink::Early(Vec::new()));
static SET_FILTER: OnceLock<Box<dyn Fn(EnvFilter) + Send + Sync>> = OnceLock::new();

fn sink() -> MutexGuard<'static, Sink> {
    SINK.lock().unwrap_or_else(|e| e.into_inner())
}

struct Writer;

impl Write for Writer {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut sink = sink();
        match &mut *sink {
            Sink::Early(early) => {
                if early.len() + buf.len() <= EARLY_MAX {
                    early.extend_from_slice(buf);
                }
            }
            Sink::File { dir, file, size } => {
                if *size + buf.len() as u64 > MAX_SIZE {
                    match rotate(dir) {
                        Ok(f) => (*file, *size) = (f, 0),
                        Err(_) => {
                            *sink = Sink::Off;
                            return Ok(buf.len());
                        }
                    }
                }
                // Schreibfehler (Platte voll …) dürfen die App nicht stören.
                if file.write_all(buf).is_ok() {
                    *size += buf.len() as u64;
                }
            }
            Sink::Off => {}
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Aktuelle Datei zur vorigen machen und eine neue anlegen
fn rotate(dir: &Path) -> std::io::Result<File> {
    let _ = std::fs::rename(dir.join(FILE), dir.join(PREVIOUS));
    File::create(dir.join(FILE))
}

/// Richtet das Protokoll ein. Vor allem anderen aufrufen.
pub fn init() {
    let (file_filter, handle) = reload::Layer::new(EnvFilter::new(NORMAL));
    tracing_subscriber::registry()
        .with(fmt::layer().with_filter(EnvFilter::from_default_env()))
        .with(
            fmt::layer()
                .with_ansi(false)
                .with_writer(|| Writer)
                .with_filter(file_filter),
        )
        .init();
    let _ = SET_FILTER.set(Box::new(move |f| {
        let _ = handle.reload(f);
    }));

    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!(%info, "Absturz");
        previous(info);
    }));
}

/// Beginn und letzte Meldung der vorigen Sitzung, aus dem Protokoll
#[derive(Debug, PartialEq)]
pub struct Session {
    /// Zeitstempel der Meldung „StarCLX gestartet“ (UTC)
    pub started: Option<String>,
    /// Zeitstempel der letzten Meldung (UTC)
    pub last_time: Option<String>,
    /// Letzte Zeile der Sitzung
    pub last: String,
}

static PREVIOUS_SESSION: OnceLock<Session> = OnceLock::new();

/// Die vorige Sitzung laut Protokoll, beim Öffnen gelesen. Hilft bei
/// „nicht sauber beendet“: wann sie lief und was zuletzt geschah.
pub fn previous_session() -> Option<&'static Session> {
    PREVIOUS_SESSION.get()
}

/// Zeitstempel am Zeilenanfang, auf Sekunden gekürzt
fn stamp(line: &str) -> Option<String> {
    let token = line.split_whitespace().next()?;
    (token.len() >= 19 && token.as_bytes()[0].is_ascii_digit() && token.as_bytes()[10] == b'T')
        .then(|| format!("{}Z", &token[..19]))
}

fn last_session(text: &str) -> Option<Session> {
    let last = text
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())?
        .trim_end();
    let started = text
        .lines()
        .rev()
        .find(|l| l.contains(STARTED))
        .and_then(stamp);
    let last_time = text.lines().rev().find_map(stamp);
    Some(Session {
        started,
        last_time,
        last: last.chars().take(500).collect(),
    })
}

/// Öffnet die Datei im Log-Ordner der App und schreibt den Puffer hinein.
pub fn open(app: &AppHandle) {
    if let Ok(dir) = dir(app)
        && let Ok(old) = std::fs::read(dir.join(FILE))
        && let Some(session) = last_session(&String::from_utf8_lossy(&old))
    {
        let _ = PREVIOUS_SESSION.set(session);
    }
    let result =
        dir(app).and_then(|dir| open_in(&dir).map_err(|e| format!("{}: {e}", dir.display())));
    if let Err(e) = result {
        *sink() = Sink::Off;
        tracing::warn!(error = %e, "Protokolldatei nicht geöffnet");
        return;
    }
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        system = %system_info().replace('\n', "; "),
        "StarCLX gestartet"
    );
}

fn open_in(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(FILE);
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let mut file = if size > MAX_SIZE {
        rotate(dir)?
    } else {
        OpenOptions::new().create(true).append(true).open(&path)?
    };
    let mut sink = sink();
    let early = match std::mem::replace(&mut *sink, Sink::Off) {
        Sink::Early(early) => early,
        _ => Vec::new(),
    };
    file.write_all(&early)?;
    let size = file.metadata()?.len();
    *sink = Sink::File {
        dir: dir.to_owned(),
        file,
        size,
    };
    Ok(())
}

/// Die Firma verlangt ausführliches Protokoll (Vorgabe `[Support] verbose`)
static FORCE_VERBOSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Ausführliches Protokoll immer an, unabhängig von der Einstellung
pub fn force_verbose() {
    FORCE_VERBOSE.store(true, std::sync::atomic::Ordering::Relaxed);
    set_verbose(true);
}

/// Schaltet zwischen normalem und ausführlichem Protokoll um.
pub fn set_verbose(verbose: bool) {
    let verbose = verbose || FORCE_VERBOSE.load(std::sync::atomic::Ordering::Relaxed);
    if let Some(set) = SET_FILTER.get() {
        set(EnvFilter::new(if verbose { VERBOSE } else { NORMAL }));
    }
}

/// Betriebssystem, Version und unter Linux Distribution und Desktop
#[cfg_attr(not(target_os = "linux"), allow(unused_mut, clippy::useless_vec))]
pub fn system_info() -> String {
    let mut lines = vec![format!(
        "{} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    )];
    #[cfg(target_os = "linux")]
    {
        let os_release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
        if let Some(name) = os_release
            .lines()
            .find_map(|l| l.strip_prefix("PRETTY_NAME="))
        {
            lines.push(name.trim_matches('"').to_owned());
        }
        if let Ok(kernel) = std::fs::read_to_string("/proc/sys/kernel/osrelease") {
            lines.push(format!("Kernel {}", kernel.trim()));
        }
        let env = |k: &str| std::env::var(k).unwrap_or_default();
        lines.push(format!(
            "Desktop {} ({})",
            env("XDG_CURRENT_DESKTOP"),
            env("XDG_SESSION_TYPE")
        ));
        if std::env::var_os("APPIMAGE").is_some() {
            lines.push("AppImage".into());
        } else if std::env::var_os("FLATPAK_ID").is_some() {
            lines.push("Flatpak".into());
        }
    }
    lines.join("\n")
}

/// Inhalt für „Protokoll speichern“: Kopf, vorige und aktuelle Datei
pub fn report(dir: &Path) -> Vec<u8> {
    let mut out = format!(
        "StarCLX {}\n{}\n\n",
        env!("CARGO_PKG_VERSION"),
        system_info()
    )
    .into_bytes();
    // Sperren, damit keine halbe Zeile mitkommt
    let _sink = sink();
    for name in [PREVIOUS, FILE] {
        if let Ok(mut f) = File::open(dir.join(name)) {
            let _ = f.read_to_end(&mut out);
        }
    }
    out
}

pub fn dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_log_dir()
        .map(crate::instances::dir)
        .map_err(|e| e.to_string())
}

/// Speichert das Protokoll an einem Ort, den der Benutzer wählt. Liefert den
/// Pfad oder `None` bei Abbruch.
#[tauri::command]
pub async fn log_export(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let dir = dir(&app)?;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title(t("Protokoll speichern"))
        .set_file_name("starclx-log.txt")
        .add_filter(t("Textdatei"), &["txt", "log"])
        .save_file(move |f| {
            let _ = tx.send(f);
        });
    let Some(target) = rx.await.map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    let target = target.into_path().map_err(|e| e.to_string())?;
    let data = tauri::async_runtime::spawn_blocking(move || report(&dir))
        .await
        .map_err(|e| e.to_string())?;
    std::fs::write(&target, data).map_err(|e| e.to_string())?;
    Ok(Some(target.to_string_lossy().into_owned()))
}

/// Öffnet den Log-Ordner im Dateimanager.
#[tauri::command]
pub fn log_open_dir(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = dir(&app)?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_previous_session() {
        assert_eq!(last_session(""), None);
        let log = "2026-11-26T01:47:22.1Z  INFO starclx_lib::log: StarCLX gestartet version=2.1.2\n\
                   2026-11-26T01:48:00.5Z  INFO x: beendet\n\
                   2026-11-26T01:49:16.5Z  INFO starclx_lib::log: StarCLX gestartet version=2.1.2\n\
                   2026-11-26T01:50:58.9Z  WARN sf_sip: weg\n\
                   Fortsetzung ohne Zeit\n\n";
        assert_eq!(
            last_session(log),
            Some(Session {
                started: Some("2026-11-26T01:49:16Z".into()),
                last_time: Some("2026-11-26T01:50:58Z".into()),
                last: "Fortsetzung ohne Zeit".into(),
            })
        );
        assert_eq!(stamp("kein Zeitstempel"), None);
    }

    #[test]
    fn rotate_keeps_previous_file() {
        let dir = std::env::temp_dir().join(format!("starclx-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(FILE), "alt\n").unwrap();
        let mut f = rotate(&dir).unwrap();
        f.write_all(b"neu\n").unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join(PREVIOUS)).unwrap(),
            "alt\n"
        );
        let r = String::from_utf8(report(&dir)).unwrap();
        assert!(r.starts_with("StarCLX "));
        assert!(r.ends_with("alt\nneu\n"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// UTC-Zeitstempel wie im Protokoll (`2026-12-23T08:11:54`), `secs` nach 1970
fn utc_stamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Kalenderdatum aus Tagen seit 1970 (H. Hinnant, civil_from_days)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Protokollzeilen der letzten `minutes` Minuten (höchstens `max` Zeilen),
/// aus der vorigen und der aktuellen Datei. Zeilen ohne Zeitstempel
/// (Fortsetzungen) gehören zur Zeile davor.
fn recent(dir: &Path, minutes: u64, max: usize) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let cutoff = utc_stamp(now.saturating_sub(minutes * 60));
    let _sink = sink();
    let mut text = std::fs::read_to_string(dir.join(PREVIOUS)).unwrap_or_default();
    text.push_str(&std::fs::read_to_string(dir.join(FILE)).unwrap_or_default());
    let mut keep = false;
    let lines: Vec<&str> = text
        .lines()
        .filter(|l| {
            if l.len() >= 19 && l.as_bytes()[10] == b'T' && l.as_bytes()[4] == b'-' {
                keep = l[..19] >= *cutoff;
            }
            keep
        })
        .collect();
    lines[lines.len().saturating_sub(max)..].join("\n")
}

/// Text für „Diagnose kopieren“: Version, System, Anmeldung, Zustand des
/// Telefons und die letzten Protokollzeilen, zum Einfügen in ein Issue
#[tauri::command]
pub async fn log_diagnosis(app: AppHandle) -> Result<String, String> {
    let dir = dir(&app)?;
    let mut out = vec![
        format!("StarCLX {} – Diagnose", env!("CARGO_PKG_VERSION")),
        system_info(),
        String::new(),
    ];
    {
        let state = app.state::<crate::AppState>();
        let session = state.session.lock().await;
        match session.as_ref() {
            Some(s) => {
                let info = s.info();
                out.push(format!(
                    "Anlage: {} (Version {}, Cloud {})",
                    info.server, info.server_version, info.cloud
                ));
                out.push(format!(
                    "Angemeldet als: {}",
                    sf_core::names::label_cached(&info.user_id)
                ));
            }
            None => out.push("Nicht angemeldet".into()),
        }
    }
    out.extend(crate::plugins::call::diagnosis(&app).await);
    out.push(String::new());
    out.push("Protokoll der letzten 15 Minuten:".into());
    let tail = tauri::async_runtime::spawn_blocking(move || recent(&dir, 15, 2000))
        .await
        .map_err(|e| e.to_string())?;
    out.push(tail);
    Ok(format!("```text\n{}\n```\n", out.join("\n")))
}

#[cfg(test)]
mod diagnosis_tests {
    use super::utc_stamp;

    #[test]
    fn stamps_like_the_log() {
        assert_eq!(utc_stamp(0), "1970-01-01T00:00:00");
        assert_eq!(utc_stamp(1_798_026_714), "2026-12-23T11:51:54");
        assert_eq!(utc_stamp(951_782_400), "2000-02-29T00:00:00");
    }
}
