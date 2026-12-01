//! Ohne GNOME (Windows): keine Erweiterung nötig.

use tauri::AppHandle;

pub fn refresh() {}

#[tauri::command]
pub fn gnome_extension_status() -> String {
    "unavailable".into()
}

#[tauri::command]
pub fn gnome_extension_install() -> Result<String, String> {
    Ok(gnome_extension_status())
}

pub fn write_state(_: &AppHandle) {}

pub fn remove_state() {}
