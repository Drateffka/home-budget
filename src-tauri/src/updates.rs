use crate::db;
use tauri::AppHandle;

pub const PUBKEY_PLACEHOLDER: &str = "REPLACE_WITH_UPDATER_PUBLIC_KEY";

fn allowed(debug_build: bool, data_dir_set: bool, pubkey: Option<&str>) -> bool {
    let has_real_key = pubkey.is_some_and(|key| !key.trim().is_empty() && key.trim() != PUBKEY_PLACEHOLDER);
    !debug_build && !data_dir_set && has_real_key
}

#[tauri::command]
pub fn updates_allowed(app: AppHandle) -> bool {
    let config = app.config();
    let pubkey = config.plugins.0.get("updater").and_then(|updater| updater.get("pubkey")).and_then(|key| key.as_str());
    allowed(cfg!(debug_assertions), db::data_dir_override().is_some(), pubkey)
}

#[tauri::command]
pub fn restart_app(app: AppHandle) {
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_need_a_release_build_the_real_data_folder_and_a_real_key() {
        let key = Some("dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk=");
        assert!(allowed(false, false, key));
        assert!(!allowed(true, false, key));
        assert!(!allowed(false, true, key));
        for pubkey in [None, Some(""), Some("  "), Some(PUBKEY_PLACEHOLDER)] {
            assert!(!allowed(false, false, pubkey), "{pubkey:?}");
        }
    }

    #[test]
    fn the_config_has_the_owners_public_key() {
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let updater = &config["plugins"]["updater"];
        assert_ne!(updater["pubkey"], PUBKEY_PLACEHOLDER);
        assert!(updater["pubkey"].as_str().unwrap().starts_with("dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6"));
        assert_eq!(updater["endpoints"][0], "https://github.com/Drateffka/home-budget/releases/latest/download/latest.json");
        assert_eq!(updater["windows"]["installMode"], "passive");
        assert_eq!(config["bundle"]["createUpdaterArtifacts"], true);
    }
}
