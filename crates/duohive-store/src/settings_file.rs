//! `settings.toml`: personal settings, read and written whole.

use std::path::Path;

use duohive_core::ports::{OrgFileError, StoreError};
use duohive_core::settings::Settings;

use crate::org_file::{parse_error, read_text, write_atomic};

/// Loads the settings; a missing file gives the defaults.
pub fn load_settings(path: &Path) -> Result<Settings, OrgFileError> {
    let Some(text) = read_text(path)? else {
        return Ok(Settings::default());
    };
    let mut settings: Settings = toml::from_str(&text).map_err(|e| parse_error(&text, &e))?;
    // A binding for the removed Org layout action is dropped, so the next save does not write it.
    settings.keys.remove("org_layout");
    Ok(settings)
}

/// Saves the settings atomically.
pub fn save_settings(path: &Path, s: &Settings) -> Result<(), StoreError> {
    let text = toml::to_string(s).map_err(|e| StoreError(format!("cannot write settings: {e}")))?;
    write_atomic(path, text.as_bytes(), None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_after_restart_round_trips() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("settings.toml");
        let off = Settings {
            resume_after_restart: false,
            ..Settings::default()
        };
        save_settings(&path, &off).expect("save");
        assert!(!load_settings(&path).expect("load").resume_after_restart);

        std::fs::write(&path, "theme = \"dark\"\n").expect("write");
        assert!(load_settings(&path).expect("load").resume_after_restart);
    }

    #[test]
    fn usage_and_chat_settings_round_trip() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("settings.toml");
        let changed = Settings {
            record_usage: false,
            offer_reviews: false,
            show_chat: true,
            usage_raw_days: 3,
            usage_summary_days: 90,
            ..Settings::default()
        };
        save_settings(&path, &changed).expect("save");
        assert_eq!(load_settings(&path).expect("load"), changed);
    }
}
