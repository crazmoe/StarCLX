//! Lesbare Namen für IDs der Anlage im Protokoll. Die Anlage meldet
//! Benutzer nur mit ihrer UUID; im Protokoll steht dann z. B.
//! `Max Muster (12) [faeeaf51]` bzw. `ich, Max Muster (12) [faeeaf51]`.
//! So sieht man in einem Log sofort, ob eine Meldung den eigenen Benutzer
//! oder einen Kollegen betrifft.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use sf_onehub::OneHub;
use sf_onehub::sf_proto::v1;

static NAMES: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);
static ME: Mutex<String> = Mutex::new(String::new());

/// Kurzform der ID für das Protokoll (die ersten 8 Zeichen reichen)
fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

fn describe(user: &v1::types::User) -> String {
    let name = format!("{} {}", user.first_name.trim(), user.last_name.trim())
        .trim()
        .to_owned();
    let number = crate::conference::internal_number(user);
    match (name.is_empty(), number.is_empty()) {
        (false, false) => format!("{name} ({number})"),
        (false, true) => name,
        (true, false) => number,
        (true, true) => String::new(),
    }
}

/// Merkt sich den Namen eines Benutzers, z. B. aus einer Suche
pub fn remember(user: &v1::types::User) {
    let Some(id) = user.user_id.as_ref().map(|u| u.id.clone()) else {
        return;
    };
    let label = describe(user);
    if !label.is_empty() {
        NAMES.lock().unwrap().insert(id, label);
    }
}

/// Eigener Benutzer, beim Anmelden
pub fn set_me(user: &v1::types::User) {
    remember(user);
    *ME.lock().unwrap() = user
        .user_id
        .as_ref()
        .map(|u| u.id.clone())
        .unwrap_or_default();
}

/// Ist das der angemeldete Benutzer?
pub fn is_me(id: &str) -> bool {
    !id.is_empty() && *ME.lock().unwrap() == id
}

fn format(id: &str, name: Option<&str>) -> String {
    let me = is_me(id);
    match (name.filter(|n| !n.is_empty()), me) {
        (Some(n), true) => format!("ich, {n} [{}]", short(id)),
        (Some(n), false) => format!("{n} [{}]", short(id)),
        (None, true) => format!("ich [{}]", short(id)),
        (None, false) => id.to_owned(),
    }
}

/// Bekannter Name ohne Nachfrage bei der Anlage
pub fn label_cached(id: &str) -> String {
    let name = NAMES.lock().unwrap().get(id).cloned();
    format(id, name.as_deref())
}

/// Name zur Benutzer-ID; fragt die Anlage beim ersten Mal (danach aus dem
/// Speicher). Gruppen-IDs und unbekannte IDs bleiben, wie sie sind.
pub async fn label(hub: &OneHub, id: &str) -> String {
    if id.is_empty() {
        return String::new();
    }
    let cached = NAMES.lock().unwrap().get(id).cloned();
    if let Some(name) = cached {
        return format(id, Some(&name));
    }
    // Benutzer-IDs sind UUIDs; Gruppen haben kurze Nummern
    if id.len() < 32 {
        return format!("Gruppe {id}");
    }
    let name = match hub
        .user()
        .get_user(v1::types::GetUserRequest {
            user_id: Some(v1::types::UserId { id: id.to_owned() }),
        })
        .await
    {
        Ok(r) => r
            .into_inner()
            .user
            .map(|u| describe(&u))
            .unwrap_or_default(),
        Err(_) => String::new(),
    };
    // Auch ein Fehlschlag wird gemerkt, damit nicht jedes Ereignis fragt
    NAMES.lock().unwrap().insert(id.to_owned(), name.clone());
    format(id, Some(&name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: &str, first: &str, last: &str) -> v1::types::User {
        v1::types::User {
            user_id: Some(v1::types::UserId { id: id.into() }),
            first_name: first.into(),
            last_name: last.into(),
            ..Default::default()
        }
    }

    #[test]
    fn labels_me_and_colleagues() {
        let me = "faeeaf51-ee7b-4b26-9898-806e6ebef612";
        let other = "0a1b2c3d-0000-0000-0000-000000000000";
        set_me(&user(me, "Max", "Muster"));
        remember(&user(other, "Erika", "Beispiel"));
        assert_eq!(label_cached(me), "ich, Max Muster [faeeaf51]");
        assert_eq!(label_cached(other), "Erika Beispiel [0a1b2c3d]");
        assert_eq!(label_cached("unbekannt"), "unbekannt");
        assert!(is_me(me));
        assert!(!is_me(other));
    }
}
