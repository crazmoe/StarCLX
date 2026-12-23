//! Plugin Call: das Softphone mit Anrufen, Halten, Rückfrage, Konferenz usw.
//! Startet bei der Anmeldung, meldet Anrufe auf dem Bus und steuert den
//! Klingelton. Gewählt wird über das primäre Telefon (Softphone oder z. B.
//! Tischtelefon); ohne Softphone steuert es die Anrufe weiter über die Anlage.

use serde::Serialize;
use sf_core::phone::{CallPhase, Phone, PhoneEvent};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::{Mutex, mpsc};

use crate::bus::{self, Event};
use crate::i18n::t;
use crate::settings::{self, Prefs};
use crate::{AppState, audio, certs, show_main_window};

#[derive(Default)]
pub struct CallState {
    phone: Mutex<Option<Phone>>,
    /// Letzter Stand fürs Neuladen der Oberfläche
    status: std::sync::Mutex<PhoneStatus>,
}

pub async fn session_ended(app: &AppHandle) {
    let phone = app.state::<CallState>().phone.lock().await.take();
    if let Some(phone) = phone {
        hand_over_primary(app, &phone).await;
    }
    audio::update_ringer(app, None);
    bus::publish(app, Event::PhoneStopped);
    update_phone_status(app, |s| *s = PhoneStatus::default());
}

pub fn session_started(app: &AppHandle, hub: sf_onehub::OneHub, host: String) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { start_phone(app, hub, host).await });
}

/// Läuft gerade ein Gespräch (auch am Tischtelefon)? Dann kein Kontowechsel.
pub fn busy(app: &AppHandle) -> bool {
    !app.state::<CallState>()
        .status
        .lock()
        .unwrap()
        .calls
        .is_empty()
}

/// ID des Softphones an der Anlage, sofern es läuft
pub async fn softphone_id(app: &AppHandle) -> Option<String> {
    app.state::<CallState>()
        .phone
        .lock()
        .await
        .as_ref()
        .and_then(|p| p.phone_id().map(str::to_owned))
}

/// Telefon, über das gewählt wird: das primäre Telefon, wie in der
/// STARFACE-App. Ist es nicht abrufbar, das Softphone, sofern es läuft.
pub async fn dial_phone_id(app: &AppHandle) -> Option<String> {
    if let Ok(hub) = crate::hub(&app.state::<AppState>()).await {
        match sf_core::account::primary_phone_id(&hub).await {
            Ok(Some(id)) => return Some(id),
            Ok(None) => {}
            Err(e) => tracing::warn!(error = %e, "Primäres Telefon nicht abrufbar"),
        }
    }
    softphone_id(app).await
}

/// Kamera-URL der Türsprechstelle, von der dieser Anruf kommt
pub async fn door_cam_url(app: &AppHandle, call_id: &str) -> Option<String> {
    app.state::<CallState>()
        .phone
        .lock()
        .await
        .as_ref()?
        .door_cam_url(call_id)
}

/// Läuft dieser Anruf noch?
pub fn has_call(app: &AppHandle, call_id: &str) -> bool {
    app.state::<CallState>()
        .status
        .lock()
        .unwrap()
        .calls
        .iter()
        .any(|c| c.id == call_id)
}

/// Nach dem Aufwachen oder einem Verbindungsabbruch: Softphone neu starten,
/// mit frischen Zugangsdaten, frisch aufgelöster Adresse der Anlage (im Büro
/// und über VPN oft eine andere) und neuer SIP-Verbindung. Ein einfaches
/// Neu-Registrieren scheitert, wenn sich davon etwas geändert hat, und baresip
/// versucht es dann erst nach immer längeren Pausen wieder. Läuft gerade ein
/// Gespräch, nur die SIP-Verbindung neu aufbauen, damit es weiterläuft.
pub async fn resume(app: &AppHandle) {
    if !settings::load(app).prefs.softphone {
        return;
    }
    if busy(app) {
        if let Some(phone) = app.state::<CallState>().phone.lock().await.as_ref() {
            phone.resume();
        }
        return;
    }
    tracing::info!("Starte das Softphone neu");
    restart_phone(app).await;
}

/// Geänderte Softphone-Einstellungen übernehmen; während eines Gesprächs
/// erst beim nächsten Start.
pub async fn apply_prefs(app: &AppHandle, old: &Prefs, prefs: &Prefs) -> Result<(), String> {
    // Rauschunterdrückung und Lautstärkeausgleich gelten sofort, auch im laufenden Gespräch
    sf_sip::set_receive_audio(prefs.rx_denoise, prefs.rx_agc, prefs.rx_gain_db);
    if !old.softphone_changed(prefs) {
        return Ok(());
    }
    if !app
        .state::<CallState>()
        .status
        .lock()
        .unwrap()
        .calls
        .is_empty()
    {
        return Err(t("Gespeichert. Das Softphone übernimmt die Änderung nach dem Gespräch beim nächsten Start.").into());
    }
    restart_phone(app).await;
    Ok(())
}

#[derive(Clone, Default, Serialize)]
pub struct PhoneStatus {
    /// "off", "starting", "ready", "error" oder "unavailable" (die Anlage
    /// gibt diesem Benutzer kein App-Telefon: Recht oder Lizenz fehlt)
    state: String,
    detail: String,
    calls: Vec<sf_core::phone::CallView>,
    muted: bool,
    /// Rückruf bei Besetzt: "available", "active" oder ""
    callback: String,
    /// Anrufsteuerung über die Anlage verfügbar (auch ohne Softphone)
    control: bool,
    /// Fingerabdruck eines neuen SIP-Zertifikats, das der Benutzer erst
    /// bestätigen muss; sonst leer
    sip_certificate: String,
}

fn update_phone_status(app: &AppHandle, f: impl FnOnce(&mut PhoneStatus)) {
    let status = {
        let state = app.state::<CallState>();
        let mut status = state.status.lock().unwrap();
        f(&mut status);
        if crate::plugins::nextcloud::caller_names_enabled(app) {
            for c in status.calls.iter_mut().filter(|c| c.remote_name.is_empty()) {
                if let Some(name) =
                    crate::plugins::nextcloud::contacts::caller_name(app, &c.remote_number)
                {
                    c.remote_name = name;
                }
            }
        }
        if status.state.is_empty() {
            status.state = "off".into();
        }
        status.clone()
    };
    crate::support::phone_state(&status.state, &status.detail);
    let _ = app.emit("phone", status);
}

async fn start_phone(app: AppHandle, hub: sf_onehub::OneHub, host: String) {
    update_phone_status(&app, |s| {
        *s = PhoneStatus {
            state: "starting".into(),
            ..Default::default()
        }
    });
    let prefs = settings::load(&app).prefs;
    let (tx, mut rx) = mpsc::unbounded_channel();
    let phone = if prefs.softphone {
        start_softphone(&app, &hub, &host, &prefs, tx.clone()).await
    } else {
        update_phone_status(&app, |s| {
            *s = PhoneStatus {
                state: "off".into(),
                detail: t("Softphone in den Einstellungen ausgeschaltet").into(),
                ..Default::default()
            }
        });
        None
    };
    // Ohne Softphone die Anrufe trotzdem über die Anlage steuern
    let phone = phone.unwrap_or_else(|| Phone::without_softphone(hub.clone(), tx));
    if app.state::<AppState>().session.lock().await.is_none() {
        return; // inzwischen abgemeldet
    }
    let softphone = phone.has_softphone();
    *app.state::<CallState>().phone.lock().await = Some(phone);
    update_phone_status(&app, |s| {
        s.control = true;
    });
    if softphone {
        bus::publish(&app, Event::PhoneReady);
    }
    while let Some(ev) = rx.recv().await {
        match ev {
            PhoneEvent::Registered { ok, detail } => {
                if ok {
                    REGISTER_FAILURES.store(0, Ordering::SeqCst);
                } else {
                    schedule_recovery(&app, &detail);
                }
                update_phone_status(&app, |s| {
                    s.state = if ok { "ready" } else { "error" }.into();
                    s.detail = detail;
                })
            }
            PhoneEvent::Calls {
                calls,
                muted,
                callback,
            } => {
                let ringing = calls
                    .iter()
                    .any(|c| c.incoming && c.phase == CallPhase::Ringing);
                let was_ringing = app
                    .state::<CallState>()
                    .status
                    .lock()
                    .unwrap()
                    .calls
                    .iter()
                    .any(|c| c.incoming && c.phase == CallPhase::Ringing);
                // Ohne Softphone klingelt das Tischtelefon selbst.
                let ring_internal = calls
                    .iter()
                    .find(|c| softphone && c.incoming && c.phase == CallPhase::Ringing)
                    .map(|c| c.internal);
                audio::update_ringer(&app, ring_internal);
                bus::publish(
                    &app,
                    Event::Calls {
                        calls: calls.clone(),
                        muted,
                    },
                );
                update_phone_status(&app, |s| {
                    s.calls = calls;
                    s.muted = muted;
                    s.callback = callback.into();
                });
                if ringing && !was_ringing && settings::load(&app).prefs.bring_to_front {
                    show_main_window(&app);
                }
            }
            PhoneEvent::Error { message } => {
                crate::support::phone_error(&app, &message);
                let _ = app.emit("phone-error", message);
            }
            PhoneEvent::SipEstablished { sip_call_id } => {
                crate::plugins::headset::audio_started();
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let prefs = settings::load(&app).prefs;
                    let route =
                        tauri::async_runtime::spawn_blocking(move || audio::call_route(&prefs))
                            .await
                            .ok()
                            .flatten();
                    if let Some((player, source)) = route
                        && (player.is_some() || source.is_some())
                    {
                        // Headset eben umgeschaltet: seine Pause gilt nicht
                        crate::plugins::headset::audio_started();
                        let state = app.state::<CallState>();
                        let result = with_phone(&state, async |p| {
                            p.set_call_audio(&sip_call_id, player.as_deref(), source.as_deref())?;
                            if cfg!(windows) {
                                p.set_default_audio(player.as_deref(), source.as_deref())?;
                            }
                            Ok(())
                        })
                        .await;
                        if let Err(e) = result {
                            tracing::warn!(error = %e, "Gespräch nicht aufs Bluetooth-Headset gelegt");
                        }
                    }
                });
            }
            PhoneEvent::SoftphoneAudio { needed } => {
                if !needed {
                    tauri::async_runtime::spawn_blocking(audio::bluetooth_call_done);
                }
            }
        }
    }
}

/// Meldet das Softphone an; `None`, wenn das scheitert (Grund im Status).
async fn start_softphone(
    app: &AppHandle,
    hub: &sf_onehub::OneHub,
    host: &str,
    prefs: &Prefs,
    tx: mpsc::UnboundedSender<PhoneEvent>,
) -> Option<Phone> {
    let mut config = audio::softphone_config(prefs).await;
    sf_sip::set_receive_audio(prefs.rx_denoise, prefs.rx_agc, prefs.rx_gain_db);
    config.trusted_fingerprints = trusted_sip_certs(app, host);
    let mut started = Phone::start(
        hub.clone(),
        host,
        &config,
        env!("CARGO_PKG_VERSION"),
        tx.clone(),
    )
    .await;
    // SIP-Zertifikat, das nicht nach dem System gilt (meist eines der
    // Anlagen-eigenen CA): Ist die Anlage selbst ausgewiesen, weil gRPC oder
    // Web ein gültiges Zertifikat haben (Let's Encrypt o. ä., Cloud), gilt
    // es ohne Rückfrage, auch wenn es sich ändert. Hat der Benutzer nur das
    // gRPC-Zertifikat bestätigt, wird es beim ersten Mal übernommen; ändert
    // es sich später, fragt der Client.
    if let Err(sf_core::phone::PhoneError::UntrustedSipCertificate { fingerprint }) = &started {
        let pinned = settings::load(app).sip_certs.contains_key(host);
        let take = match certs::pbx_trust(host).await {
            certs::PbxTrust::System => true,
            _ if is_cloud(app).await => true,
            certs::PbxTrust::Confirmed => !pinned,
            certs::PbxTrust::Unknown => false,
        };
        if take {
            tracing::info!(%host, %fingerprint, pinned, "SIP-Zertifikat ohne Rückfrage übernommen");
            remember_sip_cert(app, host, fingerprint);
            config.trusted_fingerprints = trusted_sip_certs(app, host);
            started = Phone::start(hub.clone(), host, &config, env!("CARGO_PKG_VERSION"), tx).await;
        }
    }
    match started {
        Ok(phone) => {
            if let Some(id) = phone.phone_id() {
                remember_primary(app, hub, id).await;
                if prefs.primary_on_login {
                    make_primary(app, hub, id).await;
                }
            }
            update_phone_status(app, |s| s.state = "ready".into());
            Some(phone)
        }
        Err(e) => {
            tracing::warn!(error = %e, "Softphone nicht gestartet");
            // Neustart nach gescheiterter Registrierung: weiter versuchen,
            // ausser der Benutzer muss etwas tun (Zertifikat, Recht)
            if REGISTER_FAILURES.load(Ordering::SeqCst) > 0
                && !matches!(
                    e,
                    sf_core::phone::PhoneError::NoProvisioningRight(_)
                        | sf_core::phone::PhoneError::UntrustedSipCertificate { .. }
                )
            {
                schedule_recovery(app, &e.to_string());
            }
            let detail = match &e {
                sf_core::phone::PhoneError::NoProvisioningRight(_) => t(
                    "Für deinen Benutzer ist auf der Anlage kein Softphone freigeschaltet (Lizenz oder Recht „uci_autoprovisioning“ fehlt). Anrufe laufen über dein primäres Telefon. Der Administrator kann es unter Benutzer → Rechte freischalten.",
                )
                .to_owned(),
                sf_core::phone::PhoneError::UntrustedSipCertificate { .. } => t(
                    "Das SIP-Zertifikat der Anlage ist unbekannt oder hat sich geändert. Bestätige es nur, wenn du den Fingerabdruck kennst.",
                )
                .to_owned(),
                _ => e.to_string(),
            };
            // Ohne Recht/Lizenz für App-Telefone ist das kein Fehler: Das
            // Softphone steht diesem Benutzer schlicht nicht zur Verfügung.
            // Es wird nicht angeboten und nie primäres Telefon; gewählt wird
            // über das primäre Telefon der Anlage.
            let state = match &e {
                sf_core::phone::PhoneError::NoProvisioningRight(_) => "unavailable",
                _ => "error",
            };
            let sip_certificate = match e {
                sf_core::phone::PhoneError::UntrustedSipCertificate { fingerprint } => fingerprint,
                _ => String::new(),
            };
            update_phone_status(app, |s| {
                s.state = state.into();
                s.detail = detail;
                s.sip_certificate = sip_certificate;
            });
            None
        }
    }
}

async fn is_cloud(app: &AppHandle) -> bool {
    app.state::<AppState>()
        .session
        .lock()
        .await
        .as_ref()
        .is_some_and(|s| s.info().cloud)
}

/// Bestätigte Fingerabdrücke für das SIP-Zertifikat dieser Anlage: das
/// eigens bestätigte SIP-Zertifikat und die beim Anmelden bestätigten.
fn trusted_sip_certs(app: &AppHandle, host: &str) -> Vec<String> {
    let s = settings::load(app);
    s.sip_certs
        .get(host)
        .cloned()
        .into_iter()
        .chain(s.trusted_certs.into_values().flatten())
        .collect()
}

fn remember_sip_cert(app: &AppHandle, host: &str, fingerprint: &str) {
    settings::update(app, |s| {
        s.sip_certs
            .insert(host.to_owned(), fingerprint.to_ascii_uppercase());
    });
}

/// Neues SIP-Zertifikat bestätigen und das Softphone neu starten
#[tauri::command]
pub async fn phone_trust_sip_certificate(
    app: AppHandle,
    fingerprint: String,
) -> Result<(), String> {
    let host = {
        let state = app.state::<AppState>();
        let session = state.session.lock().await;
        let session = session.as_ref().ok_or(t("Nicht angemeldet"))?;
        url::Url::parse(&session.info().server)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
            .ok_or(t("Server-Adresse ohne Hostname"))?
    };
    // Nur den Fingerabdruck, der gerade zur Bestätigung ansteht
    let pending = app
        .state::<CallState>()
        .status
        .lock()
        .unwrap()
        .sip_certificate
        .clone();
    if pending.is_empty() || !pending.eq_ignore_ascii_case(fingerprint.trim()) {
        return Err(t("Kein Zertifikat zu bestätigen").into());
    }
    remember_sip_cert(&app, &host, &pending);
    restart_phone(&app).await;
    Ok(())
}

async fn make_primary(app: &AppHandle, hub: &sf_onehub::OneHub, phone_id: &str) {
    remember_primary(app, hub, phone_id).await;
    if let Err(e) = sf_core::account::set_primary_phone(hub, phone_id).await {
        tracing::warn!(error = %e, "Softphone nicht als primäres Telefon gesetzt");
    }
}

/// Merkt sich das primäre Telefon, solange es nicht das Softphone ist; es
/// bekommt die Rolle beim Beenden zurück.
pub async fn remember_primary(app: &AppHandle, hub: &sf_onehub::OneHub, softphone_id: &str) {
    match sf_core::account::primary_phone_id(hub).await {
        Ok(Some(id)) if id != softphone_id => {
            settings::update(app, |s| {
                if let Some(a) = s.active_mut() {
                    a.primary_before = Some(id);
                }
            });
        }
        Ok(_) => {}
        Err(e) => tracing::warn!(error = %e, "Primäres Telefon nicht abrufbar"),
    }
}

/// Ohne laufendes Softphone darf es nicht primäres Telefon bleiben: Die
/// Anlage stellt das nicht selbst um, Click-to-Dial anderer Clients liefe
/// ins Leere. Die Rolle geht ans vorherige primäre Telefon zurück.
async fn hand_over_primary(app: &AppHandle, phone: &Phone) {
    let Some(own) = phone.phone_id() else {
        return;
    };
    let prefer = settings::load(app)
        .active()
        .and_then(|a| a.primary_before.clone());
    let handover = sf_core::account::hand_over_primary(phone.hub(), own, prefer.as_deref());
    match tokio::time::timeout(std::time::Duration::from_secs(3), handover).await {
        Ok(Ok(Some(id))) => tracing::info!(%id, "Primäres Telefon zurückgegeben"),
        Ok(Ok(None)) => {}
        Ok(Err(e)) => tracing::warn!(error = %e, "Primäres Telefon nicht zurückgegeben"),
        Err(_) => tracing::warn!("Primäres Telefon nicht zurückgegeben: keine Antwort"),
    }
}

#[tauri::command]
pub fn phone_status(state: State<'_, CallState>) -> PhoneStatus {
    let mut status = state.status.lock().unwrap().clone();
    if status.state.is_empty() {
        status.state = "off".into();
    }
    status
}

#[tauri::command]
pub async fn phone_dial(
    app: AppHandle,
    state: State<'_, CallState>,
    number: String,
) -> Result<(), String> {
    let number = clean_number(&number);
    if number.is_empty() {
        return Err(t("Keine Nummer").into());
    }
    // Die Anlage ruft zuerst das primäre Telefon an.
    crate::instances::ensure_free()?;
    let via = dial_phone_id(&app).await;
    {
        let status = state.status.lock().unwrap();
        tracing::info!(
            primary = via.as_deref().unwrap_or("-"),
            softphone = %status.state,
            detail = %status.detail,
            "Wählen angefordert"
        );
    }
    with_phone(&state, async |p| {
        // Läuft schon ein Gespräch an diesem Telefon, wird daraus eine
        // Rückfrage (wie im Windows-Client); so lässt sie sich vermitteln.
        if let Some(active) = p.calls().into_iter().find(|c| {
            c.phase == CallPhase::Connected && c.consultation_of.is_none() && !c.elsewhere
        }) {
            return p.consult(&active.id, &number).await;
        }
        p.dial(&number, via.as_deref()).await
    })
    .await
}

#[tauri::command]
pub async fn phone_answer(app: AppHandle, call_id: String) -> Result<(), String> {
    answer(&app, &call_id).await
}

/// Anruf annehmen, auch von der Headset-Taste
pub async fn answer(app: &AppHandle, call_id: &str) -> Result<(), String> {
    crate::instances::ensure_free()?;
    let primary = settings::load(app).prefs.primary_on_answer;
    with_phone(&app.state::<CallState>(), async |p| {
        p.answer(call_id)?;
        if primary
            && let Some(id) = p.phone_id()
            && let Ok(hub) = crate::hub(&app.state::<AppState>()).await
        {
            make_primary(app, &hub, id).await;
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn phone_hangup(state: State<'_, CallState>, call_id: String) -> Result<(), String> {
    with_phone(&state, async |p| p.hangup(&call_id).await).await
}

/// Auflegen von der Headset-Taste
pub async fn hangup(app: &AppHandle, call_id: &str) -> Result<(), String> {
    with_phone(&app.state::<CallState>(), async |p| p.hangup(call_id).await).await
}

/// Stummschalten von der Headset-Taste
pub async fn set_mute(app: &AppHandle, muted: bool) -> Result<(), String> {
    with_phone(&app.state::<CallState>(), async |p| p.set_mute(muted)).await
}

#[tauri::command]
pub async fn phone_hold(
    state: State<'_, CallState>,
    call_id: String,
    hold: bool,
) -> Result<(), String> {
    with_phone(&state, async |p| p.hold(&call_id, hold).await).await
}

/// Rückruf bei Besetzt aktivieren bzw. abbrechen
#[tauri::command]
pub async fn phone_callback(state: State<'_, CallState>) -> Result<(), String> {
    with_phone(&state, async |p| p.toggle_callback().await.map(|_| ())).await
}

#[tauri::command]
pub async fn phone_mute(state: State<'_, CallState>, muted: bool) -> Result<(), String> {
    with_phone(&state, async |p| p.set_mute(muted)).await
}

#[tauri::command]
pub async fn phone_dtmf(
    state: State<'_, CallState>,
    call_id: String,
    digits: String,
) -> Result<(), String> {
    with_phone(&state, async |p| p.send_dtmf(&call_id, &digits).await).await
}

/// Weitere Funktionen des Call Managers.
#[tauri::command]
pub async fn phone_action(
    state: State<'_, CallState>,
    action: String,
    call_id: String,
    number: Option<String>,
) -> Result<(), String> {
    // Bei "conference" enthält `number` die weiteren Anruf-IDs, kommagetrennt.
    let raw = number.unwrap_or_default();
    let number = clean_number(&raw);
    with_phone(&state, async |p| match action.as_str() {
        "forward" => p.forward(&call_id, &number).await,
        "voicemail" => p.to_voicemail(&call_id).await,
        "record" => p.record(&call_id).await,
        "open_door" => p.open_door(&call_id).await,
        "switch_phone" => p.switch_phone(&call_id).await,
        "consult" => p.consult(&call_id, &number).await,
        "transfer_consultation" => p.transfer_consultation(&call_id).await,
        // `number` enthält hier die ID des gehaltenen Gesprächs
        "transfer_calls" => p.transfer_calls(&call_id, &raw).await,
        "conference" => {
            let mut ids = vec![call_id.clone()];
            ids.extend(
                raw.split(',')
                    .filter(|id| !id.is_empty())
                    .map(str::to_owned),
            );
            p.conference(&ids).await
        }
        _ => Ok(()),
    })
    .await
}

fn clean_number(n: &str) -> String {
    n.chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '/' | '(' | ')'))
        .collect()
}

async fn with_phone(
    state: &CallState,
    f: impl AsyncFnOnce(&Phone) -> sf_core::phone::PhoneResult<()>,
) -> Result<(), String> {
    let phone = state.phone.lock().await;
    let phone = phone.as_ref().ok_or(t("Anrufsteuerung ist nicht bereit"))?;
    f(phone).await.map_err(|e| e.to_string())
}

/// Nach einer Rechteänderung: Fehlte das Recht für App-Telefone, das
/// Softphone erneut versuchen; vielleicht hat der Administrator es erteilt.
pub async fn retry_if_unavailable(app: &AppHandle) {
    let unavailable = app.state::<CallState>().status.lock().unwrap().state == "unavailable";
    if unavailable && settings::load(app).prefs.softphone {
        tracing::info!("Rechte geändert, versuche das Softphone erneut");
        restart_phone(app).await;
    }
}

/// Fehlgeschlagene Neu-Registrierungen in Folge (für die Wartezeit)
static REGISTER_FAILURES: AtomicU32 = AtomicU32::new(0);
/// Zählt geplante Neustarts; nur der zuletzt geplante läuft
static RECOVERY: AtomicU64 = AtomicU64::new(0);

/// Wartezeit vor dem n-ten Neustart nach gescheiterter Registrierung:
/// 15 s, 30 s, 1, 2, 4 Minuten, danach alle 5 Minuten
fn recovery_delay(failures: u32) -> std::time::Duration {
    let secs = 15u64 << failures.saturating_sub(1).min(5);
    std::time::Duration::from_secs(secs.min(300))
}

/// Scheitert das Neu-Registrieren des Softphones (z. B. nach rund 54 Minuten,
/// wenn die Anmeldung bei der Anlage abläuft, Issue #247), versucht baresip
/// es nur mit derselben Adresse, denselben Zugangsdaten und demselben
/// Zertifikat erneut, in immer längeren Abständen. Das Softphone bleibt dann
/// abgemeldet: Anrufe klingeln nicht, Wählen tut nichts. Deshalb neu
/// starten wie nach dem Aufwachen: frische Zugangsdaten, Adresse und
/// Zertifikatsprüfung. Während eines Gesprächs erst danach.
fn schedule_recovery(app: &AppHandle, reason: &str) {
    let failures = REGISTER_FAILURES.fetch_add(1, Ordering::SeqCst) + 1;
    let delay = recovery_delay(failures);
    let token = RECOVERY.fetch_add(1, Ordering::SeqCst) + 1;
    tracing::warn!(%reason, failures, secs = delay.as_secs(), "Softphone-Registrierung gescheitert, Neustart geplant");
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut delay = delay;
        loop {
            tokio::time::sleep(delay).await;
            if RECOVERY.load(Ordering::SeqCst) != token
                || REGISTER_FAILURES.load(Ordering::SeqCst) == 0
                || !settings::load(&app).prefs.softphone
            {
                return; // inzwischen wieder angemeldet oder neu geplant
            }
            if !busy(&app) {
                break;
            }
            delay = std::time::Duration::from_secs(15);
        }
        tracing::info!("Starte das Softphone nach gescheiterter Registrierung neu");
        restart_phone(&app).await;
    });
}

async fn restart_phone(app: &AppHandle) {
    let phone = app.state::<CallState>().phone.lock().await.take();
    // Softphone in den Einstellungen ausgeschaltet: Rolle abgeben
    if let Some(phone) = phone
        && !settings::load(app).prefs.softphone
    {
        hand_over_primary(app, &phone).await;
    }
    let state = app.state::<AppState>();
    let session = state.session.lock().await;
    let Some(session) = session.as_ref() else {
        return;
    };
    let hub = session.hub().clone();
    let host = url::Url::parse(&session.info().server)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned));
    if let Some(host) = host {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { start_phone(app, hub, host).await });
    }
}

/// Zustand des Telefons für „Diagnose kopieren“: Softphone, primäres
/// Telefon, eigene Telefone und eigener Status, wie die Anlage sie sieht
pub async fn diagnosis(app: &AppHandle) -> Vec<String> {
    let mut out = Vec::new();
    let (state, detail, calls) = {
        let s = app.state::<CallState>().status.lock().unwrap().clone();
        (s.state, s.detail, s.calls.len())
    };
    out.push(format!(
        "Softphone: {} {}",
        if state.is_empty() { "off" } else { &state },
        detail
    ));
    out.push(format!("Laufende Gespräche: {calls}"));
    out.push(format!(
        "Softphone eingeschaltet: {}",
        settings::load(app).prefs.softphone
    ));
    let own = softphone_id(app).await;
    out.push(format!(
        "Eigenes Softphone: {}",
        own.as_deref().unwrap_or("-")
    ));
    let Ok(hub) = crate::hub(&app.state::<AppState>()).await else {
        out.push("Nicht angemeldet".into());
        return out;
    };
    match tokio::time::timeout(
        std::time::Duration::from_secs(5),
        sf_core::account::phones(&hub),
    )
    .await
    {
        Ok(Ok(list)) => {
            for p in list {
                out.push(format!(
                    "Telefon: {} [{}]{}{}",
                    p.name,
                    p.id,
                    if p.primary { " (primär)" } else { "" },
                    if Some(&p.id) == own.as_ref() {
                        " (dieses Softphone)"
                    } else {
                        ""
                    }
                ));
            }
        }
        Ok(Err(e)) => out.push(format!("Telefone nicht abrufbar: {e}")),
        Err(_) => out.push("Telefone nicht abrufbar: keine Antwort".into()),
    }
    let me = app
        .state::<AppState>()
        .session
        .lock()
        .await
        .as_ref()
        .map(|s| s.info().user_id.clone())
        .unwrap_or_default();
    match tokio::time::timeout(
        std::time::Duration::from_secs(5),
        sf_core::fkeys::current_state(&hub, &me),
    )
    .await
    {
        Ok(Ok(Some(s))) => out.push(format!(
            "Eigener Status: Telefon {}, Nicht stören {}, Chat {}, Umleitung {}",
            s.telephony, s.dnd, s.chat, s.redirect
        )),
        Ok(Ok(None)) => out.push("Eigener Status: unbekannt".into()),
        Ok(Err(e)) => out.push(format!("Eigener Status nicht abrufbar: {e}")),
        Err(_) => out.push("Eigener Status nicht abrufbar: keine Antwort".into()),
    }
    out
}
