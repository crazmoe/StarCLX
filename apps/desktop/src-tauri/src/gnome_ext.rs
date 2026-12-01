//! GNOME-Erweiterung „StarCLX-Leisten“: Unter GNOME mit Wayland darf
//! StarCLX seine Fenster nicht selbst an den Rand legen (kein layer-shell).
//! Die Erweiterung tut es für die VIP-Leiste und die angedockte Schnellwahl.
//!
//! StarCLX bringt die Erweiterung mit (`gnome-extension/`), installiert sie
//! auf Wunsch unter `~/.local/share/gnome-shell/extensions` und hält sie bei
//! jedem Start auf dem Stand der App. Den gewünschten Stand (Rand, Einfahren,
//! Bildschirm, Fenstertitel) schreibt StarCLX nach
//! `$XDG_RUNTIME_DIR/starclx-dock/<pid>.json`; die Erweiterung liest ihn.

use crate::i18n::{t, tf};
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

pub const UUID: &str = "starclx-leisten@crazmoe.github.io";

const CORE: &str = include_str!("../gnome-extension/core.js");
const METADATA: &str = include_str!("../gnome-extension/metadata.json");
const HEAD_ESM: &str = include_str!("../gnome-extension/head-esm.js");
const TAIL_ESM: &str = include_str!("../gnome-extension/tail-esm.js");
const HEAD_LEGACY: &str = include_str!("../gnome-extension/head-legacy.js");
const TAIL_LEGACY: &str = include_str!("../gnome-extension/tail-legacy.js");

/// GNOME-Versionen der beiden Varianten (ab 45 ES-Module)
const SHELL_ESM: &str = r#"["45", "46", "47", "48", "49", "50"]"#;
const SHELL_LEGACY: &str = r#"["43", "44"]"#;

/// Wayland ohne layer-shell: Hier braucht es die Erweiterung
pub fn needed() -> bool {
    !crate::dock::imp::x11() && crate::dock::imp::layer_shell().is_none()
}

fn is_gnome() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP")
        .is_ok_and(|d| d.split(':').any(|p| p.eq_ignore_ascii_case("gnome")))
}

/// Hauptversion von GNOME Shell (z. B. 46)
fn shell_major() -> Option<u32> {
    let out = crate::flatpak::host_command("gnome-shell")
        .arg("--version")
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.split_whitespace()
        .find_map(|w| w.split('.').next()?.parse().ok())
}

fn dir() -> Option<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(data.join("gnome-shell/extensions").join(UUID))
}

/// Dateien der Erweiterung für diese GNOME-Version
fn files(major: u32) -> (String, String) {
    let esm = major >= 45;
    let (head, tail, shell) = if esm {
        (HEAD_ESM, TAIL_ESM, SHELL_ESM)
    } else {
        (HEAD_LEGACY, TAIL_LEGACY, SHELL_LEGACY)
    };
    let metadata = METADATA
        .replace("@UUID@", UUID)
        .replace("@SHELL@", shell)
        .replace("@VERSION@", env!("CARGO_PKG_VERSION"));
    (metadata, format!("{head}{CORE}{tail}"))
}

fn write_files(major: u32) -> std::io::Result<()> {
    let Some(dir) = dir() else {
        return Err(std::io::Error::other("HOME fehlt"));
    };
    std::fs::create_dir_all(&dir)?;
    let (metadata, js) = files(major);
    std::fs::write(dir.join("metadata.json"), metadata)?;
    std::fs::write(dir.join("extension.js"), js)
}

fn installed_version() -> Option<String> {
    let text = std::fs::read_to_string(dir()?.join("metadata.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    v.get("version-name")?.as_str().map(str::to_owned)
}

/// Beim Start: eine installierte Erweiterung auf den Stand der App bringen
/// (GNOME lädt sie erst nach dem nächsten Anmelden neu).
pub fn refresh() {
    if crate::flatpak::sandboxed() || installed_version().is_none() {
        return;
    }
    if installed_version().as_deref() == Some(env!("CARGO_PKG_VERSION")) {
        return;
    }
    if let Some(major) = shell_major()
        && let Err(e) = write_files(major)
    {
        tracing::warn!(error = %e, "GNOME-Erweiterung nicht aktualisiert");
    }
}

/// Zustand in GNOME: "active", "enabled" (eingeschaltet, wirkt nach dem
/// nächsten Anmelden), "installed", "missing" oder "unavailable" (kein GNOME
/// mit Wayland, oder Flatpak ohne Zugriff aufs System)
#[tauri::command]
pub fn gnome_extension_status() -> String {
    if !is_gnome() || !needed() || crate::flatpak::sandboxed() {
        return "unavailable".into();
    }
    if installed_version().is_none() {
        return "missing".into();
    }
    if let Ok(out) = crate::flatpak::host_command("gnome-extensions")
        .args(["info", UUID])
        .output()
    {
        let text = String::from_utf8_lossy(&out.stdout).to_uppercase();
        if text.contains("STATE: ACTIVE") || text.contains("STATE: ENABLED") {
            return "active".into();
        }
    }
    let enabled = crate::desktop::gsettings(&["get", "org.gnome.shell", "enabled-extensions"])
        .is_ok_and(|v| crate::desktop::parse_list(&v).iter().any(|u| u == UUID));
    if enabled { "enabled" } else { "installed" }.into()
}

/// Erweiterung installieren und einschalten. Unter Wayland lädt GNOME neue
/// Erweiterungen erst nach dem nächsten Anmelden.
#[tauri::command]
pub fn gnome_extension_install() -> Result<String, String> {
    if crate::flatpak::sandboxed() {
        return Err(t("Als Flatpak kann StarCLX die GNOME-Erweiterung nicht installieren.").into());
    }
    let major = shell_major().ok_or(t("GNOME Shell nicht gefunden"))?;
    if major < 43 {
        return Err(tf(
            "GNOME {v} ist zu alt (ab 43)",
            &[("v", &major.to_string())],
        ));
    }
    write_files(major).map_err(|e| {
        tf(
            "Erweiterung nicht gespeichert: {e}",
            &[("e", &e.to_string())],
        )
    })?;
    // Einschalten: in die Liste der eingeschalteten Erweiterungen, aus der
    // der ausgeschalteten heraus; Benutzer-Erweiterungen nicht gesperrt
    let set = |key: &str, add: bool| -> Result<(), String> {
        let now = crate::desktop::gsettings(&["get", "org.gnome.shell", key])?;
        let mut list = crate::desktop::parse_list(&now);
        list.retain(|u| u != UUID);
        if add {
            list.push(UUID.into());
        }
        let value = format!(
            "[{}]",
            list.iter()
                .map(|u| crate::desktop::quote(u))
                .collect::<Vec<_>>()
                .join(", ")
        );
        crate::desktop::gsettings(&["set", "org.gnome.shell", key, &value]).map(|_| ())
    };
    set("enabled-extensions", true)?;
    let _ = set("disabled-extensions", false);
    let _ =
        crate::desktop::gsettings(&["set", "org.gnome.shell", "disable-user-extensions", "false"]);
    // Läuft GNOME schon mit der Erweiterung (Neuinstallation), gleich einschalten
    let _ = crate::flatpak::host_command("gnome-extensions")
        .args(["enable", UUID])
        .output();
    Ok(gnome_extension_status())
}

#[derive(Serialize)]
struct Monitor {
    x: f64,
    y: f64,
}

#[derive(Serialize)]
struct Vip {
    on: bool,
    height: f64,
    title: String,
}

#[derive(Serialize)]
struct Quick {
    edge: String,
    autohide: bool,
    delay: u32,
    width: f64,
    strip: f64,
    title: String,
}

#[derive(Serialize)]
struct State {
    pid: u32,
    monitor: Option<Monitor>,
    vip: Vip,
    quick: Quick,
}

fn state_file() -> Option<PathBuf> {
    let run = std::env::var_os("XDG_RUNTIME_DIR")?;
    Some(
        PathBuf::from(run)
            .join("starclx-dock")
            .join(format!("{}.json", std::process::id())),
    )
}

/// Gewünschten Stand für die Erweiterung schreiben (nur wo sie gebraucht wird).
/// Läuft immer im Hauptthread: GTK/GDK (für [`needed`] und die Fenster)
/// darf nur dort benutzt werden; aus einem anderen Thread bräche der Aufruf
/// ab und mit ihm z. B. die Anmeldung.
pub fn write_state(app: &AppHandle) {
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || write_state_now(&app2));
}

fn write_state_now(app: &AppHandle) {
    if !needed() {
        return;
    }
    let Some(path) = state_file() else {
        return;
    };
    let prefs = crate::settings::load(app).prefs;
    let title = |label: &str| {
        app.get_webview_window(label)
            .and_then(|w| w.title().ok())
            .unwrap_or_default()
    };
    let monitor = ["quick", "vip", "main"]
        .iter()
        .find_map(|l| app.get_webview_window(l))
        .and_then(|w| crate::dock::pick_monitor(&w))
        .map(|m| Monitor {
            x: m.position().x as f64 / m.scale_factor(),
            y: m.position().y as f64 / m.scale_factor(),
        });
    let state = State {
        pid: std::process::id(),
        monitor,
        vip: Vip {
            on: prefs.vip_bar,
            height: crate::vipbar::HEIGHT,
            title: title("vip"),
        },
        quick: Quick {
            edge: if crate::dock::docked() {
                prefs.quick_dock.clone()
            } else {
                String::new()
            },
            autohide: prefs.quick_dock_autohide,
            delay: prefs.quick_expand_delay,
            width: 300.0,
            strip: 6.0,
            title: title("quick"),
        },
    };
    let Ok(json) = serde_json::to_vec_pretty(&state) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // Erst daneben schreiben, dann umbenennen: Die Erweiterung liest nie halbe Dateien
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, json).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

/// Beim Beenden: Die Erweiterung gibt den Platz frei
pub fn remove_state() {
    if let Some(path) = state_file() {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variante_je_gnome_version() {
        let (meta, js) = files(46);
        let m: serde_json::Value = serde_json::from_str(&meta).unwrap();
        assert_eq!(m["uuid"], UUID);
        assert!(
            m["shell-version"]
                .as_array()
                .unwrap()
                .contains(&"46".into())
        );
        assert!(js.starts_with("// Erzeugt von StarCLX (GNOME 45"));
        assert!(js.contains("export default class"));
        assert!(js.contains("var StarclxDock = class"));

        let (meta, js) = files(43);
        let m: serde_json::Value = serde_json::from_str(&meta).unwrap();
        assert!(
            m["shell-version"]
                .as_array()
                .unwrap()
                .contains(&"43".into())
        );
        assert!(js.contains("function init()"));
        assert!(!js.contains("import "));
    }
}
