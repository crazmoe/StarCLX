//! Zertifikate lokaler Anlagen bestätigen, wie im Windows-Client.
//!
//! Vor dem Login prüft die Oberfläche mit [`check_certificate`] den
//! Web-Port und den gRPC-Port der Anlage. Ist ein Zertifikat nicht
//! vertrauenswürdig (meist selbstsigniert), zeigt sie den Fingerabdruck an;
//! bestätigt der Benutzer, merkt sich [`trust_certificate`] ihn in den
//! Einstellungen.

use serde::Serialize;
use tauri::AppHandle;

use crate::settings;

#[derive(Serialize)]
pub struct UntrustedCert {
    pub host: String,
    pub port: u16,
    pub fingerprint: String,
    pub reason: String,
}

/// Lädt die bestätigten Zertifikate beim Start.
pub fn init(app: &AppHandle) {
    sf_tls::set_trusted(settings::load(app).trusted_certs.into_values().flatten());
}

/// Ergänzt `https://`, wenn nur ein Hostname eingegeben wurde.
pub fn normalize_server(server: &str) -> String {
    let server = server.trim().trim_end_matches('/');
    if server.contains("://") {
        server.to_owned()
    } else {
        format!("https://{server}")
    }
}

/// Wie sehr ist die Anlage selbst als echt ausgewiesen? Maßgeblich für
/// das SIP-Zertifikat, das baresip nicht selbst bestätigen lassen kann:
/// Die Anlage nutzt für SIP oft ein Zertifikat ihrer eigenen CA, auch wenn
/// Web und gRPC ein Zertifikat von Let's Encrypt o. ä. haben.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PbxTrust {
    /// gRPC- oder Web-Port hat ein nach dem System gültiges Zertifikat
    System,
    /// Das Zertifikat am gRPC-Port gilt, weil der Benutzer es bestätigt hat
    Confirmed,
    /// Nicht geprüft (nicht erreichbar o. ä.)
    Unknown,
}

/// Geprüft wird zuerst der gRPC-Port, weil der immer TLS spricht (auch wenn
/// die Anlage per `http://` angemeldet wurde), dann der Web-Port. Geprüft
/// wird das Zertifikat selbst, nicht die Adresse, weil dieselbe Anlage über
/// Hostname und IP erreichbar ist.
pub async fn pbx_trust(host: &str) -> PbxTrust {
    let mut result = PbxTrust::Unknown;
    for port in [sf_onehub::DEFAULT_PORT, 443] {
        match sf_tls::trust_of(host, port).await {
            Ok(sf_tls::Trust::System) => return PbxTrust::System,
            Ok(sf_tls::Trust::Confirmed) if port == sf_onehub::DEFAULT_PORT => {
                result = PbxTrust::Confirmed;
            }
            Ok(_) => {}
            Err(e) => tracing::debug!(error = %e, host, port, "Zertifikat nicht geprüft"),
        }
    }
    result
}

fn host_of(server: &str) -> Option<String> {
    url::Url::parse(server)
        .ok()?
        .host_str()
        .map(|h| h.trim_matches(['[', ']']).to_owned())
}

/// Erstes nicht vertrauenswürdiges Zertifikat der Anlage, sonst `None`.
///
/// Hat der Web-Port ein nach dem System gültiges Zertifikat (z. B. Let's
/// Encrypt), ist die Anlage damit ausgewiesen: Ein eigenes Zertifikat am
/// gRPC-Port wird dann ohne Rückfrage übernommen.
#[tauri::command]
pub async fn check_certificate(
    app: AppHandle,
    server: String,
) -> Result<Option<UntrustedCert>, String> {
    let url = url::Url::parse(&normalize_server(&server)).map_err(|e| e.to_string())?;
    let host = host_of(url.as_str()).ok_or(crate::i18n::t("Server-Adresse ohne Hostname"))?;
    let mut ports = vec![sf_onehub::DEFAULT_PORT];
    if url.scheme() == "https" {
        ports.insert(0, url.port_or_known_default().unwrap_or(443));
    }
    let mut web_valid = false;
    for port in ports {
        match sf_tls::trust_of(&host, port).await {
            Ok(sf_tls::Trust::System) => web_valid |= port != sf_onehub::DEFAULT_PORT,
            Ok(sf_tls::Trust::Confirmed) => {}
            Ok(sf_tls::Trust::Untrusted(cert)) if web_valid => {
                tracing::info!(
                    %host,
                    port,
                    fingerprint = %cert.fingerprint,
                    "Zertifikat übernommen: Web-Zertifikat der Anlage ist gültig"
                );
                trust_certificate(app.clone(), server.clone(), cert.fingerprint);
            }
            Ok(sf_tls::Trust::Untrusted(cert)) => {
                return Ok(Some(UntrustedCert {
                    host,
                    port,
                    fingerprint: cert.fingerprint,
                    reason: cert.reason,
                }));
            }
            // Nicht erreichbar o. ä.: das meldet der Login selbst genauer.
            Err(e) => tracing::info!(error = %e, %host, port, "Zertifikat nicht geprüft"),
        }
    }
    Ok(None)
}

#[tauri::command]
pub fn trust_certificate(app: AppHandle, server: String, fingerprint: String) {
    sf_tls::trust(&fingerprint);
    settings::update(&app, |s| {
        s.trusted_certs
            .entry(normalize_server(&server))
            .or_default()
            .insert(fingerprint.to_ascii_uppercase());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_hostname_gets_https() {
        assert_eq!(normalize_server(" pbx.local/ "), "https://pbx.local");
        assert_eq!(normalize_server("http://10.0.0.1"), "http://10.0.0.1");
    }

    #[test]
    fn host_without_brackets() {
        assert_eq!(host_of("https://[fd00::1]:443").as_deref(), Some("fd00::1"));
        assert_eq!(host_of("https://pbx.local").as_deref(), Some("pbx.local"));
    }
}
