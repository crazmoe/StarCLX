//! VIP-Leiste: schmale, feste Leiste am oberen Bildschirmrand mit den
//! selbst gewählten VIPs (Kollegen, Gruppen, Rufnummern) und Hinweisen auf
//! ungelesene Chats und verpasste Anrufe.
//!
//! Sie fährt nie ein und hält ihren Platz frei wie ein Panel: unter X11 über
//! `_NET_WM_STRUT_PARTIAL`, unter Wayland als layer-shell-Fläche mit
//! exklusiver Zone (nicht bei GNOME, dort bleibt es ein normales Fenster),
//! unter Windows als AppBar am oberen Rand. Sie liegt auf demselben
//! Bildschirm wie die angedockte Schnellwahl; diese reicht beim Ausfahren
//! über die VIP-Leiste hinauf und liegt darüber (siehe [`extend_up`]).

use crate::settings::Prefs;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager};

/// Höhe der Leiste (logische Pixel)
pub const HEIGHT: f64 = 40.0;

/// Leiste eingeschaltet
static ON: AtomicBool = AtomicBool::new(false);

/// Lage der Leiste in physischen Pixeln: Bildschirm, oben, Höhe
static RECT: Mutex<Option<(Option<String>, i32, i32)>> = Mutex::new(None);

/// Einstellungen übernehmen (beim Start und nach dem Speichern)
pub fn apply(app: &AppHandle, prefs: &Prefs) {
    let was = ON.swap(prefs.vip_bar, Ordering::SeqCst);
    if prefs.vip_bar {
        show(app);
    } else if was {
        if let Some(w) = app.get_webview_window("vip") {
            imp::release(&w);
            let _ = w.destroy();
        }
        *RECT.lock().unwrap() = None;
        crate::gnome_ext::write_state(app);
        // Die Schnellwahl darf den Platz oben wieder freigeben
        if crate::dock::docked() {
            crate::dock::place(app);
        }
    }
}

/// Fenster anlegen bzw. neu an den Rand legen
fn show(app: &AppHandle) {
    if app.get_webview_window("vip").is_none() {
        let builder =
            tauri::WebviewWindowBuilder::new(app, "vip", tauri::WebviewUrl::App("vip".into()))
                .title(crate::i18n::t("StarCLX VIP-Leiste"))
                .inner_size(800.0, HEIGHT)
                .decorations(false)
                .skip_taskbar(true)
                .always_on_top(true)
                .visible_on_all_workspaces(true)
                .focused(false)
                .visible(false);
        #[cfg(windows)]
        let builder = builder.shadow(false);
        if let Err(e) = crate::instances::webview(app, builder).build() {
            tracing::warn!(error = %e, "VIP-Leiste nicht geöffnet");
            return;
        }
    }
    place(app);
    watch_monitors(app);
}

/// An den oberen Rand legen
pub fn place(app: &AppHandle) {
    if !ON.load(Ordering::SeqCst) {
        return;
    }
    let Some(w) = app.get_webview_window("vip") else {
        return;
    };
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        imp::dock(&app2, &w);
    });
}

/// Waagrechter Bereich der Leiste (physisch): der ganze Bildschirm ohne den
/// Platz, den eine fest angedockte Schnellwahl freihält
fn span(prefs: &Prefs, mon: &tauri::Monitor) -> (i32, i32) {
    let m = *mon.position();
    let s = *mon.size();
    let (mut x0, mut x1) = (m.x, m.x + s.width as i32);
    if crate::dock::docked() && !prefs.quick_dock_autohide {
        let quick = (300.0 * mon.scale_factor()).round() as i32;
        if prefs.quick_dock == "left" {
            x0 += quick;
        } else {
            x1 -= quick;
        }
    }
    (x0, x1)
}

/// Oberer Rand für die Leiste: der des Arbeitsbereichs, aber ohne den
/// Platz, den die Leiste selbst schon freihält (sonst rutschte sie bei jedem
/// neuen Anlegen um ihre Höhe nach unten). Windows fragt die AppBar-Lage ab.
#[cfg(target_os = "linux")]
fn top_of(mon: &tauri::Monitor) -> i32 {
    let area_y = mon.work_area().position.y;
    match &*RECT.lock().unwrap() {
        Some((name, y, h)) if name.as_ref() == mon.name() && area_y >= *y && area_y <= y + h => *y,
        _ => area_y,
    }
}

/// Für die angedockte Schnellwahl: oberen Rand `y` (und Höhe `h`) auf den
/// Anfang der VIP-Leiste hinaufziehen, wenn diese auf dem Bildschirm liegt
/// und den Arbeitsbereich schon verkleinert hat. So fährt die Schnellwahl
/// über die VIP-Leiste aus, statt darunter zu beginnen.
pub fn extend_up(mon: &tauri::Monitor, y: i32, h: u32) -> (i32, u32) {
    match &*RECT.lock().unwrap() {
        Some((name, vy, vh)) if name.as_ref() == mon.name() && *vy < y && y <= vy + vh => {
            (*vy, h + (y - vy) as u32)
        }
        _ => (y, h),
    }
}

/// Bildschirm an- oder abgesteckt: Leiste neu anlegen
fn watch_monitors(app: &AppHandle) {
    static WATCHING: AtomicBool = AtomicBool::new(false);
    if WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let mut last = None;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let Some(w) = app
                .get_webview_window("vip")
                .filter(|_| ON.load(Ordering::SeqCst))
            else {
                last = None;
                continue;
            };
            let now: Vec<_> = w
                .available_monitors()
                .unwrap_or_default()
                .iter()
                .map(|m| (m.name().cloned(), *m.position(), *m.size()))
                .collect();
            if last.as_ref().is_some_and(|l| *l != now) {
                place(&app);
            }
            last = Some(now);
        }
    });
}

/// Klick auf ein Abzeichen: Hauptfenster mit Chat oder Rufliste zeigen.
/// `tab` = "chat" oder "journal", `peer` = Chat-Adresse
#[tauri::command]
pub fn vip_open(app: AppHandle, tab: String, peer: Option<String>) {
    use tauri::Emitter;
    crate::show_main_window(&app);
    let _ = app.emit_to(
        "main",
        "vip-open",
        serde_json::json!({ "tab": tab, "peer": peer }),
    );
}

/// Präsenz der VIP-Kollegen und -Gruppen verfolgen (wie bei den Favoriten)
#[tauri::command]
pub async fn vip_watch(
    app: AppHandle,
    state: tauri::State<'_, crate::AppState>,
    mut users: Vec<String>,
    mut groups: Vec<String>,
) -> Result<(), String> {
    users.sort();
    users.dedup();
    groups.sort();
    groups.dedup();
    let hub = crate::hub(&state).await?;
    crate::plugins::fkeys::watch_vips(&app, hub, users, groups).await;
    Ok(())
}

/// Beim Beenden den reservierten Platz freigeben
pub fn release(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("vip") {
        imp::release(&w);
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use crate::dock::imp::{active_window, layer_shell, raise, x11};
    use gtk::glib::object::ObjectType;
    use gtk::prelude::*;
    use libloading::Symbol;
    use std::os::raw::{c_int, c_ulong, c_void};
    use std::sync::atomic::{AtomicBool, Ordering};
    use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

    // Werte aus gtk-layer-shell.h
    const LAYER_TOP: c_int = 2;
    const EDGE_LEFT: c_int = 0;
    const EDGE_RIGHT: c_int = 1;
    const EDGE_TOP: c_int = 2;
    const KEYBOARD_NONE: c_int = 0;

    static LAYER: AtomicBool = AtomicBool::new(false);
    static DOCK_HINT: AtomicBool = AtomicBool::new(false);
    static WATCHING: AtomicBool = AtomicBool::new(false);

    pub fn dock(app: &AppHandle, w: &WebviewWindow) {
        if x11() {
            dock_x11(app, w);
        } else {
            dock_layer(w);
        }
    }

    fn dock_layer(w: &WebviewWindow) {
        let Ok(gw) = w.gtk_window() else {
            return;
        };
        let height = super::HEIGHT as i32;
        let Some(lib) = layer_shell() else {
            // GNOME unter Wayland: Lage übernimmt die Erweiterung
            // „StarCLX-Leisten“ (siehe gnome_ext); ohne sie ein normales Fenster
            // Ohne Erweiterung mit Titelleiste, damit man sie verschieben kann
            let ext = crate::gnome_ext::gnome_extension_status() == "active";
            let _ = w.set_decorations(!ext);
            if !ext {
                let _ = w.set_size(tauri::LogicalSize::new(800.0, super::HEIGHT));
            }
            let _ = w.show();
            crate::gnome_ext::write_state(w.app_handle());
            return;
        };
        let win = gw.as_ptr() as *mut c_void;
        unsafe {
            let anchor: Symbol<unsafe extern "C" fn(*mut c_void, c_int, c_int)> =
                match lib.get(b"gtk_layer_set_anchor\0") {
                    Ok(f) => f,
                    Err(_) => return,
                };
            if !LAYER.swap(true, Ordering::SeqCst) {
                gw.hide();
                if gw.is_realized() {
                    gw.unrealize();
                }
                if let Ok(init) =
                    lib.get::<unsafe extern "C" fn(*mut c_void)>(b"gtk_layer_init_for_window\0")
                {
                    init(win);
                }
                if let Ok(f) =
                    lib.get::<unsafe extern "C" fn(*mut c_void, c_int)>(b"gtk_layer_set_layer\0")
                {
                    f(win, LAYER_TOP);
                }
                if let Ok(f) = lib.get::<unsafe extern "C" fn(*mut c_void, c_int)>(
                    b"gtk_layer_set_keyboard_mode\0",
                ) {
                    f(win, KEYBOARD_NONE);
                }
            }
            anchor(win, EDGE_TOP, 1);
            anchor(win, EDGE_LEFT, 1);
            anchor(win, EDGE_RIGHT, 1);
            if let Ok(f) = lib
                .get::<unsafe extern "C" fn(*mut c_void, c_int)>(b"gtk_layer_set_exclusive_zone\0")
            {
                f(win, height);
            }
        }
        gw.set_size_request(-1, height);
        // Ohne Ziehränder (Mauszeiger „Grösse ändern“ am Rand)
        gw.set_resizable(false);
        gw.resize(1, height);
        gw.show_all();
    }

    fn dock_x11(app: &AppHandle, w: &WebviewWindow) {
        let Some(mon) = crate::dock::pick_monitor(w) else {
            return;
        };
        let prefs = crate::settings::load(app).prefs;
        let scale = mon.scale_factor();
        let h = (super::HEIGHT * scale).round() as i32;
        let (x0, x1) = super::span(&prefs, &mon);
        let y = super::top_of(&mon);
        let _ = w.set_decorations(false);
        let _ = w.set_skip_taskbar(true);
        let _ = w.set_always_on_top(true);
        let _ = w.set_visible_on_all_workspaces(true);
        if let Ok(gw) = w.gtk_window()
            && !DOCK_HINT.swap(true, Ordering::SeqCst)
        {
            gw.hide();
            gw.set_type_hint(gtk::gdk::WindowTypeHint::Dock);
            gw.set_accept_focus(false);
        }
        // Gleich hier anlegen: `w.show()` wirkt erst später in der
        // Ereignisschleife. Ohne GDK-Fenster fehlte beim ersten Anlegen der
        // freigehaltene Platz (unten), bis die Leiste ein zweites Mal kam.
        if let Ok(gw) = w.gtk_window() {
            gw.realize();
        }
        // Feste Grösse ohne Ziehränder (sonst zeigt der Mauszeiger am oberen
        // und unteren Rand „Grösse ändern“). Ein nicht veränderbares
        // GTK-Fenster nimmt die angeforderte Grösse, darum diese mitsetzen.
        if let Ok(gw) = w.gtk_window() {
            gw.set_size_request(
                ((x1 - x0) as f64 / scale).round().max(1.0) as i32,
                super::HEIGHT as i32,
            );
        }
        let _ = w.set_resizable(false);
        let _ = w.set_size(PhysicalSize::new((x1 - x0).max(1) as u32, h as u32));
        let _ = w.set_position(PhysicalPosition::new(x0, y));
        let _ = w.show();
        raise(w);
        crate::dock::raise_quick(app);
        *super::RECT.lock().unwrap() = Some((mon.name().cloned(), y, h));
        watch(app);

        // Platz freihalten wie ein Panel (Koordinaten relativ zum ganzen Bildschirm)
        let Ok(gw) = w.gtk_window() else {
            return;
        };
        let Some(gdk_win) = gw.window() else {
            return;
        };
        let mut strut: [c_ulong; 12] = [0; 12];
        strut[2] = (y + h) as c_ulong;
        strut[8] = x0 as c_ulong;
        strut[9] = (x1 - 1).max(x0) as c_ulong;
        gtk::gdk::property_change(
            &gdk_win,
            &gtk::gdk::Atom::intern("_NET_WM_STRUT_PARTIAL"),
            &gtk::gdk::Atom::intern("CARDINAL"),
            32,
            gtk::gdk::PropMode::Replace,
            gtk::gdk::ChangeData::ULongs(&strut),
        );
    }

    /// X11: Wechselt das aktive Fenster, die Leiste wieder nach oben holen
    /// (danach die Schnellwahl, damit sie über der VIP-Leiste bleibt)
    fn watch(app: &AppHandle) {
        if WATCHING.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = app.clone();
        let mut active: Option<gtk::gdk::Window> = None;
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(250), move || {
            if let Some(w) = app.get_webview_window("vip") {
                let now = active_window();
                if now != active {
                    active = now;
                    raise(&w);
                    crate::dock::raise_quick(&app);
                }
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    pub fn release(_: &WebviewWindow) {
        LAYER.store(false, Ordering::SeqCst);
        DOCK_HINT.store(false, Ordering::SeqCst);
    }
}

#[cfg(windows)]
mod imp {
    use crate::dock::imp::{appbar, fullscreen_on, raise, shell_window, show_hide};
    use std::sync::atomic::{AtomicBool, Ordering};
    use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::Shell::{ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClientRect, GetForegroundWindow, GetWindowRect, HWND_TOPMOST, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos,
    };

    static APPBAR: AtomicBool = AtomicBool::new(false);
    static WATCHING: AtomicBool = AtomicBool::new(false);

    pub fn dock(app: &AppHandle, w: &WebviewWindow) {
        let Ok(raw) = w.hwnd() else {
            return;
        };
        let hwnd = HWND(raw.0 as _);
        let Some(mon) = crate::dock::pick_monitor(w) else {
            return;
        };
        let prefs = crate::settings::load(app).prefs;
        let h = (super::HEIGHT * mon.scale_factor()).round() as i32;
        let (x0, x1) = super::span(&prefs, &mon);
        let _ = w.set_decorations(false);
        let _ = w.set_shadow(false);
        let _ = w.set_skip_taskbar(true);
        let _ = w.set_always_on_top(true);
        let _ = w.set_resizable(false);
        if !APPBAR.swap(true, Ordering::SeqCst) {
            appbar(hwnd, ABE_TOP, RECT::default(), ABM_NEW);
        }
        let m = mon.position();
        let s = mon.size();
        let mut rc = RECT {
            left: m.x,
            top: m.y,
            right: m.x + s.width as i32,
            bottom: m.y + s.height as i32,
        };
        rc = appbar(hwnd, ABE_TOP, rc, ABM_QUERYPOS);
        rc.bottom = rc.top + h;
        rc = appbar(hwnd, ABE_TOP, rc, ABM_SETPOS);
        // Waagrecht selbst: neben einer fest angedockten Schnellwahl
        rc.left = x0;
        rc.right = x1;
        let _ = w.set_size(PhysicalSize::new(
            (rc.right - rc.left).max(1) as u32,
            (rc.bottom - rc.top).max(1) as u32,
        ));
        let _ = w.set_position(PhysicalPosition::new(rc.left, rc.top));
        let _ = w.show();
        // Das Fenster muss genau den freigehaltenen Platz belegen. `set_size`
        // rechnet einen (unsichtbaren) Rahmen dazu; dann war das Fenster
        // höher als der reservierte Streifen, und der nie bemalte Rest
        // zeigte alte Bildschirminhalte über dem nächsten Fenster. Darum die
        // äussere Lage selbst setzen und nachmessen.
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                rc.left,
                rc.top,
                (rc.right - rc.left).max(1),
                (rc.bottom - rc.top).max(1),
                SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
        }
        let mut outer = RECT::default();
        let mut client = RECT::default();
        unsafe {
            let _ = GetWindowRect(hwnd, &mut outer);
            let _ = GetClientRect(hwnd, &mut client);
        }
        tracing::info!(
            reserved = ?(rc.left, rc.top, rc.right, rc.bottom),
            window = ?(outer.left, outer.top, outer.right, outer.bottom),
            client = ?(client.right, client.bottom),
            scale = mon.scale_factor(),
            "VIP-Leiste angelegt"
        );
        // Weicht die Höhe trotzdem ab, den Platz nach dem echten Fenster freihalten
        if outer.bottom - outer.top != rc.bottom - rc.top && outer.bottom > outer.top {
            let mut fix = rc;
            fix.bottom = fix.top + (outer.bottom - outer.top);
            let fix = appbar(hwnd, ABE_TOP, fix, ABM_SETPOS);
            rc.bottom = fix.bottom;
        }
        *super::RECT.lock().unwrap() = Some((mon.name().cloned(), rc.top, rc.bottom - rc.top));
        raise(hwnd);
        crate::dock::raise_quick(app);
        watch(app);
    }

    /// Wechselt das aktive Fenster, die Leiste wieder nach oben holen
    /// (danach die Schnellwahl, damit sie über der VIP-Leiste bleibt)
    fn watch(app: &AppHandle) {
        if WATCHING.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = app.clone();
        std::thread::spawn(move || {
            let mut foreground = 0isize;
            let mut hidden = false;
            loop {
                std::thread::sleep(std::time::Duration::from_millis(250));
                let Some(w) = app.get_webview_window("vip") else {
                    hidden = false;
                    continue;
                };
                let Ok(raw) = w.hwnd() else {
                    continue;
                };
                let hwnd = HWND(raw.0 as _);
                // Vollbildprogramm (z. B. Remotedesktop) vorne: Leiste
                // ausblenden, sonst verdeckt sie dessen oberen Rand. Der
                // freigehaltene Platz bleibt, das Vollbild liegt ohnehin darüber.
                let full = fullscreen_on(&w);
                if full != hidden {
                    hidden = full;
                    show_hide(hwnd, !full);
                    if !full {
                        crate::dock::raise_quick(&app);
                    }
                }
                let fg_hwnd = unsafe { GetForegroundWindow() };
                let fg = fg_hwnd.0 as isize;
                if fg == foreground {
                    continue;
                }
                foreground = fg;
                if full || shell_window(fg_hwnd) {
                    continue;
                }
                raise(hwnd);
                crate::dock::raise_quick(&app);
            }
        });
    }

    pub fn release(w: &WebviewWindow) {
        if APPBAR.swap(false, Ordering::SeqCst)
            && let Ok(raw) = w.hwnd()
        {
            appbar(HWND(raw.0 as _), 0, RECT::default(), ABM_REMOVE);
        }
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod imp {
    use tauri::{AppHandle, WebviewWindow};
    pub fn dock(_: &AppHandle, w: &WebviewWindow) {
        let _ = w.show();
    }
    pub fn release(_: &WebviewWindow) {}
}
