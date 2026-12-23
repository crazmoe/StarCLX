//! Desktop-App. Anmeldung im eigenen Anmeldefenster, das die Rückkehr über
//! `starface-app://login` abfängt, stilles Wiederanmelden mit dem
//! Refresh-Token aus dem Schlüsselbund, ein Tray-Symbol und das Softphone.
//!
//! Linux und Windows teilen sich den Code; wo es nicht geht, gibt es je eine
//! Variante mit derselben Schnittstelle (`instances`, `shortcuts`, `flatpak`).

mod audio;
mod bus;
mod certs;
mod connection;
mod desktop;
mod dock;
#[cfg(target_os = "linux")]
mod flatpak;
#[cfg(not(target_os = "linux"))]
#[path = "flatpak_none.rs"]
mod flatpak;
#[cfg(target_os = "linux")]
mod gnome_ext;
#[cfg(not(target_os = "linux"))]
#[path = "gnome_ext_none.rs"]
mod gnome_ext;
mod i18n;
mod instances;
mod log;
mod login;
mod plugins;
mod policy;
mod presence;
mod settings;
#[cfg(target_os = "linux")]
mod shortcuts;
#[cfg(windows)]
#[path = "shortcuts_win.rs"]
mod shortcuts;
mod support;
mod vipbar;
mod wake;
mod zoom;

use bus::Event;
use i18n::{t, tf};
use plugins::{busylight, chat, favorites, fkeys, reach, voicemail};
use serde::Serialize;
use settings::Prefs;
use sf_core::{Session, SessionEvent};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_opener::OpenerExt;
use tokio::sync::{Mutex, mpsc};

/// Beenden läuft: Aufräumen vor dem Beenden ist erledigt bzw. unterwegs
static EXITING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Hauptfenster wurde beim Minimieren in den Tray versteckt und ist seither
/// nicht wieder normal angezeigt worden
static IN_TRAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

struct PendingLogin {
    server: String,
    auth: sf_auth::Client,
    pkce: sf_auth::Pkce,
    state: String,
}

pub(crate) struct AppState {
    pending: Mutex<Option<PendingLogin>>,
    session: Mutex<Option<Session>>,
    events: mpsc::UnboundedSender<SessionEvent>,
    /// Ein Kontowechsel zur Zeit
    switching: Mutex<()>,
    /// Rufnummer aus einem tel:-Link, bis die Oberfläche sie abholt; leer
    /// heisst: Link ohne Nummer
    dial_request: std::sync::Mutex<Option<String>>,
}

#[derive(Clone, Serialize)]
struct SessionInfo {
    server: String,
    server_version: String,
    display_name: String,
    /// OneHub-ID des angemeldeten Users (Profilbild, eigene Präsenz)
    user_id: String,
}

impl From<&sf_core::SessionInfo> for SessionInfo {
    fn from(i: &sf_core::SessionInfo) -> Self {
        Self {
            server: i.server.clone(),
            server_version: i.server_version.clone(),
            display_name: format!("{} {}", i.first_name, i.last_name)
                .trim()
                .to_owned(),
            user_id: i.user_id.clone(),
        }
    }
}

/// SIGTERM/SIGHUP (Abmelden, Herunterfahren, `kill`) beenden die App
/// sauber: Softphone abgeben, Markierung für Fehlerberichte entfernen.
#[cfg(unix)]
fn quit_on_signal(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        use tokio::signal::unix::{SignalKind, signal};
        let (Ok(mut term), Ok(mut hup)) = (
            signal(SignalKind::terminate()),
            signal(SignalKind::hangup()),
        ) else {
            tracing::warn!("Signale zum Beenden nicht abgefangen");
            return;
        };
        let name = tokio::select! {
            _ = term.recv() => "SIGTERM",
            _ = hup.recv() => "SIGHUP",
        };
        tracing::info!(signal = name, "Signal zum Beenden erhalten");
        app.exit(0);
    });
}

pub(crate) fn show_main_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        // Erst den Minimiert-Zustand aufheben, dann zeigen: GTK zeigt ein
        // minimiert verstecktes Fenster sonst wieder nur minimiert an, und
        // der Fokus scheitert, solange es als minimiert gilt.
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Kleines Fenster mit Rufnummernfeld und Besetztlampenfeldern
pub(crate) fn show_quick_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("quick") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        dock::place(app);
        return;
    }
    let builder =
        tauri::WebviewWindowBuilder::new(app, "quick", tauri::WebviewUrl::App("quick".into()))
            .title(t("StarCLX Schnellwahl"))
            .inner_size(340.0, 480.0)
            .min_inner_size(260.0, 240.0);
    if let Err(e) = instances::webview(app, builder).build() {
        tracing::warn!(error = %e, "Schnellwahl-Fenster nicht geöffnet");
    }
    instances::apply_titles(app);
    dock::place(app);
}

/// Hauptfenster aus tauri.conf.json, mit dem Webview-Speicher des Profils
fn create_main_window(app: &AppHandle) -> tauri::Result<()> {
    let Some(config) = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == "main")
        .cloned()
    else {
        return Ok(());
    };
    let builder = tauri::WebviewWindowBuilder::from_config(app, &config)?;
    instances::webview(app, builder).build()?;
    Ok(())
}

/// Weiterer Start mit dieser Kommandozeile: Tastenkürzel, Links oder nur
/// das Fenster zeigen
pub(crate) fn activate(app: &AppHandle, argv: &[String]) {
    if let Some(action) = desktop::action_from_args(argv) {
        desktop::run_action(app, action);
        return;
    }
    let urls: Vec<String> = argv
        .iter()
        .skip(1)
        .filter(|a| a.contains(':') && url::Url::parse(a).is_ok())
        .cloned()
        .collect();
    if urls.is_empty() {
        show_main_window(app);
    } else {
        handle_urls(app, urls);
    }
}

/// Schnellwahl schliessen (Esc); das Fenster bleibt für das nächste Mal bestehen.
#[tauri::command]
fn quick_hide(app: AppHandle) {
    // Angedockt bleibt die Leiste stehen (eingefahren, falls so gewählt).
    if dock::docked() {
        return dock::quick_dock_expand(app, false);
    }
    if let Some(w) = app.get_webview_window("quick") {
        let _ = w.hide();
    }
}

/// Tooltip des Tray-Symbols (angemeldeter Benutzer oder „abgemeldet“) und,
/// wenn mehrere StarCLX laufen, die Anlage im Fenstertitel
fn set_tray_tooltip(app: &AppHandle, session: Option<&Session>) {
    let label = session.map(|s| {
        (
            host_of(&s.info().server),
            SessionInfo::from(s.info()).display_name,
        )
    });
    instances::set_label(app, label);
}

async fn set_session(app: &AppHandle, session: Option<Session>) {
    set_tray_tooltip(app, session.as_ref());
    connection::reset(app);
    // Erst alles von der alten Sitzung beenden, dann ggf. neu starten.
    plugins::session_ended(app).await;
    // Erst jetzt als aktives Konto merken: Beim Beenden der alten Sitzung
    // gelten noch deren Einstellungen (z. B. das vorherige primäre Telefon).
    if let Some(s) = &session {
        let info = SessionInfo::from(s.info());
        let before = settings::load(app);
        settings::update(app, |st| {
            st.remember(&info.server, &info.user_id, &info.display_name);
        });
        // Jedes Konto hat eigene Oberfläche und Nextcloud
        let after = settings::load(app);
        if after.prefs != before.prefs {
            let _ = app.emit_to("quick", "prefs-saved", ());
            let _ = app.emit_to("vip", "prefs-saved", ());
            // VIP-Leiste (ein, aus, andere VIPs) und Schnellwahl des neuen Kontos
            desktop::apply_window(app, &after.prefs);
        }
        plugins::nextcloud::account_switched(app, before.nextcloud);
    }
    rebuild_tray_menu(app, session.as_ref());
    let login = session.as_ref().and_then(|s| {
        let host = url::Url::parse(&s.info().server)
            .ok()?
            .host_str()?
            .to_owned();
        Some(plugins::Login {
            hub: s.hub().clone(),
            host,
            user_id: s.info().user_id.clone(),
            display_name: SessionInfo::from(s.info()).display_name,
        })
    });
    *app.state::<AppState>().session.lock().await = session;
    if let Some(login) = login {
        plugins::session_started(app, login).await;
    }
}

/// Zuletzt benutzte Anlage, um das Anmeldefeld vorzubelegen.
/// Lizenzen der mitgelieferten Fremdkomponenten (Einstellungen → Konto →
/// Lizenz). Erzeugt von `scripts/third-party-licenses.mjs`.
#[tauri::command]
fn third_party_licenses() -> &'static str {
    include_str!("../THIRD-PARTY-LICENSES.txt")
}

#[tauri::command]
fn last_server(app: AppHandle) -> Option<String> {
    settings::load(&app).last_server
}

/// Stilles Wiederanmelden beim Start. `None` heisst: Browser-Login nötig.
#[tauri::command]
async fn restore_session(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<SessionInfo>, String> {
    if let Some(session) = state.session.lock().await.as_ref() {
        return Ok(Some(session.info().into()));
    }
    let saved = settings::load(&app);
    let Some(server) = saved.last_server else {
        return Ok(None);
    };
    match Session::restore(&server, saved.last_user.as_deref(), state.events.clone())
        .await
        .map_err(|e| e.to_string())?
    {
        Some(session) => {
            let info = SessionInfo::from(session.info());
            set_session(&app, Some(session)).await;
            Ok(Some(info))
        }
        None => Ok(None),
    }
}

/// Startet den Login im eigenen Anmeldefenster oder, mit `browser`, im
/// Systembrowser. Mit `fresh` (weiteres Konto hinzufügen) fragt der Login
/// immer nach den Zugangsdaten, statt die letzte Anmeldung zu übernehmen.
#[tauri::command]
async fn start_login(
    app: AppHandle,
    state: State<'_, AppState>,
    server: String,
    browser: Option<bool>,
    fresh: Option<bool>,
) -> Result<(), String> {
    // Eine vom System gesperrte Anlage gilt immer
    let server = match policy::get().server() {
        Some(locked) if policy::get().is_locked("server") => certs::normalize_server(locked),
        _ => certs::normalize_server(&server),
    };
    let auth = sf_auth::Client::discover(&server)
        .await
        .map_err(|e| e.to_string())?;
    let pkce = sf_auth::Pkce::generate().map_err(|e| e.to_string())?;
    let login_state = sf_auth::Pkce::generate()
        .map_err(|e| e.to_string())?
        .verifier;
    let url = auth
        .authorize_url_with(&pkce, &login_state, fresh.unwrap_or(false))
        .map_err(|e| e.to_string())?;
    *state.pending.lock().await = Some(PendingLogin {
        server,
        auth,
        pkce,
        state: login_state,
    });
    if browser.unwrap_or(false) {
        app.opener()
            .open_url(url.as_str(), None::<&str>)
            .map_err(|e| e.to_string())
    } else {
        login::open(&app, &url).map_err(|e| e.to_string())
    }
}

/// Vom System gesperrte Einstellungen (Schlüssel wie in `Prefs`, dazu
/// `server`), in der Oberfläche ausgegraut
#[tauri::command]
fn locked_prefs() -> Vec<String> {
    policy::get().locked.clone()
}

#[tauri::command]
fn get_prefs(app: AppHandle) -> Prefs {
    settings::load(&app).prefs
}

/// Speichert die Einstellungen. Ändert sich etwas am Softphone, startet es neu,
/// sofern gerade kein Gespräch läuft.
#[tauri::command]
async fn save_prefs(
    app: AppHandle,
    state: State<'_, AppState>,
    mut prefs: Prefs,
) -> Result<(), String> {
    let old = settings::load(&app).prefs;
    policy::get().enforce(&mut prefs);
    // Der eigene Status kommt aus dem Menü bzw. von der Anlage; ein länger
    // offener Einstellungsdialog darf ihn nicht mit altem Stand überschreiben.
    prefs.chat_availability.clone_from(&old.chat_availability);
    prefs.chat_text.clone_from(&old.chat_text);
    prefs.chat_presets.clone_from(&old.chat_presets);
    settings::update(&app, |s| s.prefs = prefs.clone());
    if old.language != prefs.language {
        i18n::set_language(&prefs.language);
        relabel(&app, state.session.lock().await.as_ref());
    }
    log::set_verbose(prefs.verbose_log);
    plugins::nextcloud::apply_prefs(&app, &prefs);
    bus::publish(&app, Event::PrefsSaved);
    // Die Schnellwahl zeigt je nach Einstellung andere Tasten
    let _ = app.emit_to("quick", "prefs-saved", ());
    let _ = app.emit_to("vip", "prefs-saved", ());
    desktop::apply_window(&app, &prefs);
    if old.quick_dock != prefs.quick_dock {
        relabel(&app, state.session.lock().await.as_ref());
    }
    // Links, Autostart und Tastenkürzel gehören dem Hauptclient
    if !instances::is_main() {
        return plugins::call::apply_prefs(&app, &old, &prefs).await;
    }
    if old.handle_tel_links != prefs.handle_tel_links {
        desktop::register_schemes(&app, prefs.handle_tel_links);
    }
    desktop::apply_autostart(prefs.autostart, old.autostart != prefs.autostart).map_err(|e| {
        tf(
            "Gespeichert, aber Autostart nicht eingerichtet: {e}",
            &[("e", &e)],
        )
    })?;
    if old.hotkeys != prefs.hotkeys || prefs.hotkeys.enabled {
        desktop::apply_hotkeys(&app, &prefs.hotkeys).map_err(|e| {
            tf(
                "Gespeichert, aber Tastenkürzel nicht eingetragen: {e}",
                &[("e", &e)],
            )
        })?;
    }
    plugins::call::apply_prefs(&app, &old, &prefs).await
}

pub(crate) async fn hub(state: &AppState) -> Result<sf_onehub::OneHub, String> {
    // Ohne Verbindung sofort abbrechen statt auf die Zeitüberschreitung zu warten
    if !connection::online() {
        return Err(t("Keine Verbindung zur Anlage").to_owned());
    }
    state
        .session
        .lock()
        .await
        .as_ref()
        .map(|s| s.hub().clone())
        .ok_or_else(|| t("Nicht angemeldet").to_owned())
}

#[tauri::command]
async fn signaling_numbers(
    state: State<'_, AppState>,
) -> Result<Vec<sf_core::account::SignalingNumber>, String> {
    sf_core::account::signaling_numbers(&hub(&state).await?)
        .await
        .map_err(|e| e.to_string())
}

/// Rechte des Benutzers auf der Anlage; `None`, wenn unbekannt (dann
/// bietet die Oberfläche alles an und verlässt sich auf die Fehlermeldungen).
#[tauri::command]
async fn permissions(state: State<'_, AppState>) -> Result<Option<Vec<String>>, String> {
    match sf_core::account::permissions(&hub(&state).await?).await {
        Ok(list) => Ok(list),
        Err(e) => {
            tracing::warn!(error = %e, "Rechte nicht abgefragt");
            Ok(None)
        }
    }
}

/// Eigene Telefone mit dem primären
#[tauri::command]
async fn phones(state: State<'_, AppState>) -> Result<Vec<sf_core::account::PhoneView>, String> {
    sf_core::account::phones(&hub(&state).await?)
        .await
        .map_err(|e| e.to_string())
}

/// Primäres Telefon wählen (klingelt bei Anrufen, wählt bei Click-to-Dial)
#[tauri::command]
async fn set_primary_phone(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let hub = hub(&state).await?;
    // Wird das Softphone primär, bekommt das bisherige die Rolle beim
    // Beenden zurück.
    if let Some(soft) = plugins::call::softphone_id(&app).await
        && soft == id
    {
        plugins::call::remember_primary(&app, &hub, &soft).await;
    }
    sf_core::account::set_primary_phone(&hub, &id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_signaling_number(state: State<'_, AppState>, id: String) -> Result<(), String> {
    sf_core::account::set_signaling_number(&hub(&state).await?, &id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn logout(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let session = state.session.lock().await.take();
    set_session(&app, None).await;
    if let Some(session) = session {
        session.logout().await.map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Gespeichertes Konto für die Oberfläche
#[derive(Clone, Serialize)]
struct AccountView {
    server: String,
    user_id: String,
    display_name: String,
    /// Gerade angemeldet
    active: bool,
}

/// Gespeicherte Konten; ist die Anlage vom System gesperrt, nur deren
async fn account_list(app: &AppHandle) -> Vec<AccountView> {
    let current = app
        .state::<AppState>()
        .session
        .lock()
        .await
        .as_ref()
        .map(|s| (s.info().server.clone(), s.info().user_id.clone()));
    settings::load(app)
        .accounts
        .into_iter()
        .filter(|a| server_allowed(&a.server))
        .map(|a| AccountView {
            active: current
                .as_ref()
                .is_some_and(|(s, u)| *s == a.server && *u == a.user_id),
            server: a.server,
            user_id: a.user_id,
            display_name: a.display_name,
        })
        .collect()
}

/// Gilt eine vom System gesperrte Anlage, nur diese
fn server_allowed(server: &str) -> bool {
    match policy::get().server() {
        Some(locked) if policy::get().is_locked("server") => {
            certs::normalize_server(locked) == server
        }
        _ => true,
    }
}

#[tauri::command]
async fn accounts(app: AppHandle) -> Vec<AccountView> {
    account_list(&app).await
}

/// Trennt die laufende Sitzung, ohne abzumelden: Das Token bleibt im
/// Schlüsselbund, das Konto lässt sich später ohne Login wieder verbinden.
async fn disconnect_session(app: &AppHandle) {
    let session = app.state::<AppState>().session.lock().await.take();
    set_session(app, None).await;
    drop(session);
}

/// Für „Konto hinzufügen“: trennen, danach zeigt die Oberfläche die Anmeldung
#[tauri::command]
async fn disconnect(app: AppHandle) -> Result<(), String> {
    if plugins::call::busy(&app) {
        return Err(t("Während eines Gesprächs lässt sich das Konto nicht wechseln").into());
    }
    let state = app.state::<AppState>();
    let _guard = state.switching.lock().await;
    disconnect_session(&app).await;
    Ok(())
}

/// Wechselt zu einem gespeicherten Konto. Die Oberfläche erfährt das Ergebnis
/// über „session“ oder, wenn ein neuer Login nötig ist, „account-login“.
#[tauri::command]
async fn switch_account(app: AppHandle, server: String, user_id: String) -> Result<(), String> {
    switch_to(&app, server, user_id).await
}

#[derive(Clone, Serialize)]
struct AccountLogin {
    server: String,
    notice: String,
}

async fn switch_to(app: &AppHandle, server: String, user_id: String) -> Result<(), String> {
    if plugins::call::busy(app) {
        return Err(t("Während eines Gesprächs lässt sich das Konto nicht wechseln").into());
    }
    if !server_allowed(&server) {
        return Err(t("Diese Anlage ist vom System nicht freigegeben").into());
    }
    let state = app.state::<AppState>();
    let _guard = state.switching.lock().await;
    if state
        .session
        .lock()
        .await
        .as_ref()
        .is_some_and(|s| s.info().server == server && s.info().user_id == user_id)
    {
        return Ok(());
    }
    let _ = app.emit("switching", ());
    disconnect_session(app).await;
    let restored = Session::restore(&server, Some(&user_id), state.events.clone()).await;
    let notice = match restored {
        Ok(Some(session)) => {
            let info = SessionInfo::from(session.info());
            set_session(app, Some(session)).await;
            let _ = app.emit("session", info);
            return Ok(());
        }
        Ok(None) => t("Bitte für dieses Konto erneut anmelden").to_owned(),
        Err(e) => tf(
            "Automatische Anmeldung fehlgeschlagen: {e}",
            &[("e", &e.to_string())],
        ),
    };
    // Anmeldefeld mit der gewählten Anlage vorbelegen
    settings::update(app, |s| {
        s.last_server = Some(server.clone());
        s.last_user = Some(user_id);
    });
    let _ = app.emit("account-login", AccountLogin { server, notice });
    Ok(())
}

/// Nimmt ein Konto aus der Liste und meldet es ab (Token widerrufen und
/// aus dem Schlüsselbund löschen). Beim angemeldeten Konto wie „Abmelden“.
#[tauri::command]
async fn forget_account(
    app: AppHandle,
    state: State<'_, AppState>,
    server: String,
    user_id: String,
) -> Result<(), String> {
    let _guard = state.switching.lock().await;
    let active = state
        .session
        .lock()
        .await
        .as_ref()
        .is_some_and(|s| s.info().server == server && s.info().user_id == user_id);
    if active {
        logout(app.clone(), state.clone()).await?;
    } else {
        Session::forget(&server, &user_id).await;
    }
    settings::update(&app, |s| s.forget(&server, &user_id));
    let session = state.session.lock().await;
    rebuild_tray_menu(&app, session.as_ref());
    Ok(())
}

async fn finish_login(app: &AppHandle, redirect: &str) -> Result<SessionInfo, String> {
    let state = app.state::<AppState>();
    let pending = state
        .pending
        .lock()
        .await
        .take()
        .ok_or(t("Kein Login ausstehend"))?;
    tracing::info!(redirect = %sf_auth::redacted_redirect(redirect), "Rücksprung vom Login");
    let code = sf_auth::code_from_redirect(redirect, &pending.state).map_err(|e| match e {
        sf_auth::RedirectError::Denied { error, description } => tf(
            "Die Anlage hat die Anmeldung abgelehnt: {e}",
            &[("e", format!("{error} {description}").trim())],
        ),
        sf_auth::RedirectError::StateMismatch => {
            t("Die Antwort gehört zu einem älteren Anmeldeversuch. Bitte erneut anmelden.").into()
        }
        sf_auth::RedirectError::NoCode => {
            t("Antwort der Anlage enthält keinen gültigen Code").into()
        }
    })?;
    let tokens = pending
        .auth
        .exchange_code(&code, &pending.pkce)
        .await
        .map_err(|e| e.to_string())?;
    tracing::info!(token = %tokens.summary(), "Token erhalten");
    let session = Session::start(&pending.server, pending.auth, tokens, state.events.clone())
        .await
        .map_err(|e| e.to_string())?;
    let info = SessionInfo::from(session.info());
    set_session(app, Some(session)).await;
    Ok(info)
}

/// Rufnummer aus einem tel:-Link abholen (beim Start und nach "dial-request")
#[tauri::command]
fn take_dial_request(state: State<'_, AppState>) -> Option<String> {
    state.dial_request.lock().unwrap().take()
}

pub(crate) fn handle_urls(app: &AppHandle, urls: Vec<String>) {
    for url in urls {
        if desktop::is_tel_url(&url) {
            // Ausgeschaltet: Die .desktop-Datei des Pakets meldet tel: trotzdem an
            if !settings::load(app).prefs.handle_tel_links {
                continue;
            }
            let number = desktop::number_from_url(&url).unwrap_or_default();
            *app.state::<AppState>().dial_request.lock().unwrap() = Some(number);
            show_main_window(app);
            let _ = app.emit("dial-request", ());
            continue;
        }
        if !url.starts_with(sf_auth::REDIRECT_URI) {
            continue;
        }
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            // Rücksprung aus dem Systembrowser kommt beim Hauptclient an,
            // gehört aber vielleicht zur Anmeldung einer anderen Instanz.
            if !owns_login(&app, &url).await && instances::others() > 0 {
                if instances::is_main() {
                    instances::forward_link(&url);
                }
                return;
            }
            show_main_window(&app);
            let _ = match finish_login(&app, &url).await {
                Ok(info) => app.emit("session", info),
                Err(e) => {
                    support::login_failed(&app, &e);
                    app.emit("login-error", e)
                }
            };
        });
    }
}

/// Gehört der Rücksprung zur ausstehenden Anmeldung dieser Instanz?
async fn owns_login(app: &AppHandle, redirect: &str) -> bool {
    app.state::<AppState>()
        .pending
        .lock()
        .await
        .as_ref()
        .is_some_and(|p| {
            !matches!(
                sf_auth::code_from_redirect(redirect, &p.state),
                Err(sf_auth::RedirectError::StateMismatch)
            )
        })
}

/// Menü des Tray-Symbols in der eingestellten Sprache. Mit mehreren
/// gespeicherten Konten gibt es „Konto wechseln“; das angemeldete ist
/// ausgegraut.
fn tray_menu(app: &AppHandle, session: Option<&Session>) -> tauri::Result<Menu<tauri::Wry>> {
    let open = MenuItem::with_id(app, "open", t("Öffnen"), true, None::<&str>)?;
    // Ohne Anmeldung gibt es nichts zu wählen und nichts abzumelden
    let signed_in = session.is_some();
    let quick = MenuItem::with_id(app, "quick", t("Schnellwahl"), signed_in, None::<&str>)?;
    let logout_item = MenuItem::with_id(app, "logout", t("Abmelden"), signed_in, None::<&str>)?;
    let another = MenuItem::with_id(
        app,
        "instance-new",
        t("Weitere Anlage öffnen"),
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", t("Beenden"), true, None::<&str>)?;
    // Oben die Anlage dieser Instanz, damit man mehrere auseinanderhält
    let system = session.map_or_else(
        || t("nicht angemeldet").to_owned(),
        |s| host_of(&s.info().server),
    );
    let header = MenuItem::with_id(app, "system", system, false, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let accounts: Vec<_> = settings::load(app)
        .accounts
        .into_iter()
        .enumerate()
        .filter(|(_, a)| server_allowed(&a.server))
        .collect();
    type Item<'a> = &'a dyn tauri::menu::IsMenuItem<tauri::Wry>;
    let mut top: Vec<Item> = vec![&header, &separator, &open];
    // Angedockt steht die Schnellwahl ohnehin am Bildschirmrand.
    if !dock::docked() {
        top.push(&quick);
    }
    if instances::MULTI {
        top.push(&another);
    }
    let bottom: [Item; 2] = [&logout_item, &quit];
    if accounts.len() < 2 {
        return Menu::with_items(app, &[top, bottom.to_vec()].concat());
    }
    let items = accounts
        .iter()
        .map(|(i, a)| {
            let active = session
                .is_some_and(|s| s.info().server == a.server && s.info().user_id == a.user_id);
            MenuItem::with_id(
                app,
                format!("account:{i}"),
                account_label(a),
                !active,
                None::<&str>,
            )
        })
        .collect::<tauri::Result<Vec<_>>>()?;
    let refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = items
        .iter()
        .map(|i| i as &dyn tauri::menu::IsMenuItem<tauri::Wry>)
        .collect();
    let switch = Submenu::with_items(app, t("Konto wechseln"), true, &refs)?;
    top.push(&switch);
    Menu::with_items(app, &[top, bottom.to_vec()].concat())
}

/// Rechnername der Anlage, sonst die Adresse, wie sie ist
fn host_of(server: &str) -> String {
    url::Url::parse(server)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_else(|| server.to_owned())
}

/// „Name (anlage.example.com)“
fn account_label(a: &settings::Account) -> String {
    let host = a
        .server
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    if a.display_name.is_empty() {
        host.to_owned()
    } else {
        format!("{} ({host})", a.display_name)
    }
}

fn rebuild_tray_menu(app: &AppHandle, session: Option<&Session>) {
    if let Some(tray) = app.tray_by_id(&instances::tray_id()) {
        match tray_menu(app, session) {
            Ok(menu) => {
                let _ = tray.set_menu(Some(menu));
            }
            Err(e) => tracing::warn!(error = %e, "Tray-Menü nicht neu aufgebaut"),
        }
    }
}

/// Nach einem Sprachwechsel: Tray und offene Fenster neu beschriften
fn relabel(app: &AppHandle, session: Option<&Session>) {
    rebuild_tray_menu(app, session);
    set_tray_tooltip(app, session);
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = tray_menu(app, None)?;
    let mut tray = TrayIconBuilder::with_id(instances::tray_id())
        .tooltip(t("StarCLX: abgemeldet"))
        .menu(&menu)
        // Menü mit rechts, Doppelklick links öffnet das Hauptfenster
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main_window(app),
            "quick" => show_quick_window(app),
            "logout" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let state = app.state::<AppState>();
                    if let Err(e) = logout(app.clone(), state).await {
                        tracing::warn!(error = %e, "Abmelden fehlgeschlagen");
                    }
                    let _ = app.emit("logged-out", t("Abgemeldet"));
                    show_main_window(&app);
                });
            }
            "instance-new" => instances::open_new(app),
            "quit" => instances::quit(app),
            id => {
                let Some(account) = id
                    .strip_prefix("account:")
                    .and_then(|i| i.parse::<usize>().ok())
                    .and_then(|i| settings::load(app).accounts.into_iter().nth(i))
                else {
                    return;
                };
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    show_main_window(&app);
                    if let Err(e) = switch_to(&app, account.server, account.user_id).await {
                        let _ = app.emit("switch-error", e);
                    }
                });
            }
        });
    if let Some(icon) = instances::icon(app) {
        tray = tray.icon(icon);
    }
    tray.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    log::init();
    if let Err(e) = sf_auth::secret::init_system_store() {
        tracing::error!(error = %e, "Schlüsselbund nicht verfügbar; Anmeldung wird nicht gespeichert");
    }

    // Ein Link (starface-app://, tel: …) startet einen zweiten Prozess; der
    // reicht die URL an den Hauptclient weiter und endet.
    // Tastenkürzel kommen als `--action …` über denselben Weg.
    if !instances::init() {
        return;
    }

    let (events_tx, mut events_rx) = mpsc::unbounded_channel();

    let builder = tauri::Builder::default();
    // Unter Windows meldet die App die Kürzel selbst systemweit an.
    #[cfg(windows)]
    let builder = builder.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    builder
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(zoom::init())
        .manage(chat::ChatState::default())
        .manage(reach::ReachState::default())
        .manage(fkeys::FkeyState::default())
        .manage(favorites::FavoriteState::default())
        .manage(voicemail::VoicemailState::default())
        .manage(audio::AudioState::default())
        .manage(bus::Bus::default())
        .manage(plugins::call::CallState::default())
        .manage(plugins::conference::ConferenceState::default())
        .manage(plugins::queue::QueueState::default())
        .manage(plugins::doorcam::DoorCamState::default())
        .manage(plugins::journal::JournalState::default())
        .manage(plugins::recordings::RecordingsState::default())
        .manage(plugins::nextcloud::NextcloudState::default())
        .manage(busylight::BusylightState::default())
        .manage(plugins::headset::HeadsetState::default())
        .manage(AppState {
            pending: Mutex::default(),
            session: Mutex::default(),
            events: events_tx,
            switching: Mutex::default(),
            dial_request: std::sync::Mutex::default(),
        })
        .setup(move |app| {
            log::open(app.handle());
            settings::seed_profile(app.handle());
            instances::install_desktop_entry(app.handle(), None);
            create_main_window(app.handle())?;
            plugins::start(app.handle());
            certs::init(app.handle());
            presence::start(app.handle());
            wake::start(app.handle());
            connection::start(app.handle());
            support::start(app.handle());
            #[cfg(unix)]
            quit_on_signal(app.handle());
            let prefs = settings::load(app.handle()).prefs;
            log::set_verbose(prefs.verbose_log);
            i18n::set_language(&prefs.language);
            gnome_ext::refresh();
            desktop::apply_window(app.handle(), &prefs);
            desktop::show_on_start(app.handle(), &prefs);
            // Desktop-Anbindung nur im Hauptclient; weitere Instanzen
            // startet er selbst wieder.
            if instances::is_main() {
                // Unter Windows hiess StarCLX früher StarCMX
                #[cfg(windows)]
                desktop::remove_starcmx_leftovers();
                // Tastenkürzel neu eintragen, damit sie nach einem Update
                // oder der Umbenennung auf das aktuelle Programm zeigen.
                if prefs.hotkeys.enabled
                    && let Err(e) = desktop::apply_hotkeys(app.handle(), &prefs.hotkeys)
                {
                    tracing::warn!(error = %e, "Tastenkürzel nicht eingetragen");
                }
                if let Err(e) = desktop::apply_autostart(prefs.autostart, false) {
                    tracing::warn!(error = %e, "Autostart nicht eingerichtet");
                }
                // starface-app:// und ggf. tel:/callto:/sip: für das laufende Binary
                desktop::register_schemes(app.handle(), prefs.handle_tel_links);
            }
            // Kaltstart über einen tel:-Link; ein Login-Rücksprung kann jetzt
            // keinen ausstehenden Login mehr haben.
            if let Ok(Some(urls)) = app.deep_link().get_current() {
                handle_urls(
                    app.handle(),
                    urls.iter()
                        .map(|u| u.to_string())
                        .filter(|u| !u.starts_with(sf_auth::REDIRECT_URI))
                        .collect(),
                );
            }
            let handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                handle_urls(
                    &handle,
                    event.urls().iter().map(|u| u.to_string()).collect(),
                );
            });
            build_tray(app.handle())?;
            instances::ready(app.handle());

            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                while let Some(event) = events_rx.recv().await {
                    match event {
                        SessionEvent::LoggedOut { key, reason } => {
                            // Meldung einer inzwischen getrennten Sitzung
                            // (Kontowechsel) betrifft die laufende nicht
                            let state = handle.state::<AppState>();
                            let mut current = state.session.lock().await;
                            if current.as_ref().is_none_or(|s| s.key() != key) {
                                continue;
                            }
                            let ended = current.take();
                            drop(current);
                            set_session(&handle, None).await;
                            drop(ended);
                            let _ = handle.emit(
                                "logged-out",
                                tf("Sitzung beendet: {reason}", &[("reason", &reason)]),
                            );
                            show_main_window(&handle);
                        }
                    }
                }
            });
            Ok(())
        })
        // Schliessen versteckt Haupt- und Schnellwahlfenster nur; die App
        // bleibt im Tray erreichbar. Andere Fenster (Anmeldung) schliessen
        // wirklich, sonst scheitert die nächste Anmeldung am vorhandenen Label.
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. }
                if matches!(window.label(), "main" | "quick") =>
            {
                let _ = window.hide();
                api.prevent_close();
            }
            // Minimieren kommt unter Linux als Grössenänderung an. Versteckt
            // wird nur beim Übergang: Beim Zeigen aus dem Tray meldet GTK
            // noch Grössenänderungen mit veraltetem Minimiert-Zustand, die
            // das Fenster sonst gleich wieder verstecken würden.
            WindowEvent::Resized(_) if window.label() == "main" => {
                use std::sync::atomic::Ordering;
                if !window.is_minimized().unwrap_or(false) {
                    // Wieder normal sichtbar; den beim Zeigen übersprungenen
                    // Fokus nachholen
                    if IN_TRAY.swap(false, Ordering::AcqRel) {
                        let _ = window.set_focus();
                    }
                } else if !IN_TRAY.load(Ordering::Acquire)
                    && settings::load(window.app_handle()).prefs.minimize_to_tray
                {
                    IN_TRAY.store(true, Ordering::Release);
                    let _ = window.hide();
                }
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            last_server,
            locked_prefs,
            quick_hide,
            dock::quick_dock_expand,
            dock::quick_dock_focus,
            vipbar::vip_open,
            vipbar::vip_watch,
            gnome_ext::gnome_extension_status,
            gnome_ext::gnome_extension_install,
            busylight::busylight_info,
            busylight::busylight_test,
            plugins::headset::headset_info,
            instances::instances_busy,
            plugins::headset::headset_test,
            restore_session,
            connection::connection_online,
            certs::check_certificate,
            certs::trust_certificate,
            start_login,
            logout,
            accounts,
            switch_account,
            disconnect,
            forget_account,
            plugins::call::phone_status,
            plugins::call::phone_dial,
            plugins::call::phone_answer,
            plugins::call::phone_hangup,
            plugins::call::phone_hold,
            plugins::call::phone_mute,
            plugins::call::phone_callback,
            plugins::call::phone_dtmf,
            plugins::call::phone_action,
            plugins::call::phone_trust_sip_certificate,
            plugins::doorcam::doorcam_watch,
            plugins::doorcam::doorcam_stop,
            get_prefs,
            save_prefs,
            signaling_numbers,
            set_signaling_number,
            permissions,
            phones,
            set_primary_phone,
            plugins::contacts::contacts_search,
            plugins::contacts::contacts_folders,
            plugins::contacts::contacts_list,
            plugins::contacts::contact_get,
            plugins::contacts::contact_form,
            plugins::contacts::contact_save,
            plugins::contacts::contact_delete,
            plugins::journal::journal_entries,
            plugins::journal::journal_action,
            chat::chat_status,
            chat::chat_set_own,
            chat::chat_delete_preset,
            chat::chat_recent,
            chat::chat_conversation,
            chat::chat_send,
            chat::chat_create_room,
            chat::chat_leave_room,
            chat::chat_transfers,
            chat::chat_pick_files,
            chat::chat_send_files,
            chat::chat_accept_file,
            chat::chat_decline_file,
            chat::chat_cancel_file,
            chat::chat_open_file,
            chat::chat_show_file,
            chat::default_download_dir,
            desktop::desktop_info,
            shortcuts::configure_hotkeys,
            take_dial_request,
            plugins::callactions::call_action_run,
            reach::redirects,
            reach::redirect_enable,
            reach::redirect_update,
            reach::fmc_phones,
            reach::fmc_save,
            reach::fmc_enable,
            reach::fmc_delete,
            reach::mailboxes,
            reach::mailbox_record,
            fkeys::fkeys_load,
            fkeys::fkey_presence,
            favorites::favorites,
            favorites::favorite_category_create,
            favorites::favorite_category_rename,
            favorites::favorite_category_move,
            favorites::favorite_category_delete,
            favorites::favorite_create,
            favorites::favorite_rename,
            favorites::favorite_move,
            favorites::favorite_delete,
            favorites::favorite_search,
            favorites::favorite_chat_jid,
            favorites::favorite_groups,
            favorites::favorite_group_login,
            fkeys::fkey_avatar,
            fkeys::account_pick_avatar,
            fkeys::account_set_avatar,
            fkeys::account_delete_avatar,
            fkeys::account_change_password,
            fkeys::account_license,
            third_party_licenses,
            fkeys::fkey_save,
            fkeys::fkey_delete,
            fkeys::fkeys_reorder,
            fkeys::fkey_dnd,
            fkeys::fkey_groups,
            fkeys::fkey_modules,
            fkeys::fkey_module_toggle,
            fkeys::fkey_group_toggle,
            fkeys::fkey_park,
            fkeys::fkey_grab,
            fkeys::fkey_calls,
            fkeys::fkey_redirect_options,
            fkeys::fkey_set_ask,
            fkeys::fkey_redirect_program,
            fkeys::fkey_redirect_restore,
            voicemail::voicemails,
            voicemail::voicemail_audio,
            voicemail::voicemail_save,
            voicemail::voicemail_move,
            voicemail::voicemail_delete,
            voicemail::voicemail_via_phone,
            plugins::recordings::recordings,
            plugins::recordings::recording_audio,
            plugins::recordings::recording_save,
            plugins::recordings::recording_delete,
            plugins::nextcloud::nextcloud_status,
            plugins::nextcloud::nextcloud_check_certificate,
            plugins::nextcloud::nextcloud_connect,
            plugins::nextcloud::nextcloud_cancel,
            plugins::nextcloud::nextcloud_disconnect,
            plugins::nextcloud::nextcloud_sync,
            plugins::nextcloud::nextcloud_set_book,
            plugins::nextcloud::nextcloud_share_recording,
            plugins::nextcloud::nextcloud_share_text,
            plugins::queue::queues,
            plugins::queue::queue_login,
            plugins::queue::queue_grab,
            plugins::queue::queue_journal,
            plugins::conference::conferences,
            plugins::conference::conference_save,
            plugins::conference::conference_delete,
            plugins::conference::conference_start,
            chat::pick_download_dir,
            log::log_export,
            log::log_diagnosis,
            log::log_open_dir,
            support::support_info,
            support::support_notice_seen,
            support::support_send,
            audio::audio_info,
            audio::audio_preview,
            audio::device_names,
            audio::audio_stop,
            audio::mic_test,
            audio::pick_ringtone
        ])
        .build(tauri::generate_context!())
        .expect("Tauri-App konnte nicht starten")
        .run(|app, event| {
            // Ende der Ereignisschleife, auch beim Abmelden/Herunterfahren
            // von Windows (WM_ENDSESSION), wo kein ExitRequested kommt und
            // der Prozess gleich danach endet: als sauber beendet vermerken.
            if let tauri::RunEvent::Exit = event {
                tracing::info!("StarCLX beendet");
                support::stop();
                return;
            }
            // Vor dem Beenden das Softphone abgeben, damit es nicht primäres
            // Telefon bleibt; danach wirklich beenden.
            if let tauri::RunEvent::ExitRequested { code, api, .. } = event
                && !EXITING.swap(true, std::sync::atomic::Ordering::SeqCst)
            {
                api.prevent_exit();
                support::stop();
                dock::release(app);
                vipbar::release(app);
                gnome_ext::remove_state();
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    support::stop_beat(&app).await;
                    plugins::call::session_ended(&app).await;
                    app.exit(code.unwrap_or(0));
                });
            }
        });
}
