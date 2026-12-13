//! What the web app keeps in localStorage (weight profiles, highlights, attribute colours, saved
//! formations, Best XI, squad and backroom settings, shortlists, theme, ...), here in one JSON file:
//! `%APPDATA%/Scout Reporter/local-storage.json`.
//!
//! The file is one object of key to value, where each value is the exact localStorage string (JSON
//! text for most keys, plain text for a few such as `theme`). So the keys and values are the web
//! app's, and the Electron app's Local Storage can be copied in verbatim ([`LocalStore::prefill`],
//! Phase 4). Typed access goes through [`LocalStore::get_json`] / [`LocalStore::set_json`].
//!
//! Every change is written at once (to a temporary file, then renamed over the old one), so a crash
//! never leaves a half-written file. Writes are small and happen on user actions only.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// The file name in the user data folder.
pub const FILE: &str = "local-storage.json";

/// The web app's keys, for reference and typo-free use.
pub mod keys {
    pub use scoutreporter_core::settings::keys::{ATTRIBUTE_COLOR_PROFILES, HIGHLIGHT_PROFILES, WEIGHT_PROFILES};
    /// "light" or "dark"; missing follows the system.
    pub const THEME: &str = "theme";
    /// The stored scan loaded into the screens.
    pub const ACTIVE_SNAPSHOT: &str = "desktopActiveSnapshot";
    /// The update version whose banner was closed.
    pub const UPDATE_DISMISSED: &str = "desktopUpdateDismissed";
    pub const SAVED_FORMATIONS: &str = "savedFormations";
    pub const BEST_XI_SETTINGS: &str = "bestXiSettings";
    pub const SQUAD_ANALYSIS_SETTINGS: &str = "squadAnalysisSettings";
    pub const BEST_BACKROOM_SETTINGS: &str = "bestBackroomSettings";
    pub const SCOUTING: &str = "scoutReporterScouting";
    pub const PLAYERS_SHOW_MY_CLUB: &str = "playersShowMyClub";
    pub const STAFF_SHOW_MY_CLUB: &str = "staffShowMyClub";
    /// When the Electron app's settings were copied in (electron_import.rs); set once.
    pub const ELECTRON_IMPORT: &str = "desktopElectronImport";
}

#[derive(Debug, Default)]
pub struct LocalStore {
    file: Option<PathBuf>,
    items: BTreeMap<String, String>,
}

impl LocalStore {
    /// The store in `user_data` (empty when the file is missing or unreadable).
    pub fn open(user_data: &Path) -> LocalStore {
        let file = user_data.join(FILE);
        let items = fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        LocalStore { file: Some(file), items }
    }

    /// A store that is never written (tests).
    pub fn in_memory() -> LocalStore {
        LocalStore::default()
    }

    /// Whether the file existed with something in it (the Electron import runs only when not).
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The localStorage string under `key`.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.items.get(key).map(String::as_str)
    }

    /// `JSON.parse(localStorage.getItem(key))`; None when missing or not the expected shape.
    pub fn get_json<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        serde_json::from_str(self.get(key)?).ok()
    }

    /// `localStorage.setItem(key, value)`.
    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        let value = value.into();
        if self.items.get(key) == Some(&value) {
            return;
        }
        self.items.insert(key.to_string(), value);
        self.save();
    }

    /// `localStorage.setItem(key, JSON.stringify(value))`.
    pub fn set_json<T: Serialize + ?Sized>(&mut self, key: &str, value: &T) {
        if let Ok(text) = serde_json::to_string(value) {
            self.set(key, text);
        }
    }

    /// `localStorage.removeItem(key)`.
    pub fn remove(&mut self, key: &str) {
        if self.items.remove(key).is_some() {
            self.save();
        }
    }

    /// Fill in keys from elsewhere (the Electron app's Local Storage) without replacing any
    /// already set. Returns how many were added.
    pub fn prefill(&mut self, items: impl IntoIterator<Item = (String, String)>) -> usize {
        let mut added = 0;
        for (k, v) in items {
            if let std::collections::btree_map::Entry::Vacant(e) = self.items.entry(k) {
                e.insert(v);
                added += 1;
            }
        }
        if added > 0 {
            self.save();
        }
        added
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.items.keys().map(String::as_str)
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        if let Err(e) = write_atomic(file, &self.items) {
            eprintln!("Could not save {}: {e}", file.display());
        }
    }
}

fn write_atomic(file: &Path, items: &BTreeMap<String, String>) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_string_pretty(items).map_err(std::io::Error::other)?;
    let tmp = file.with_extension("json.tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_web_apps_strings_and_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = LocalStore::open(dir.path());
        assert!(s.is_empty());
        s.set(keys::THEME, "dark");
        s.set_json("bestXiSettings", &serde_json::json!({ "formation": "4-3-3" }));
        assert_eq!(s.get(keys::THEME), Some("dark"));
        assert_eq!(s.get("bestXiSettings"), Some(r#"{"formation":"4-3-3"}"#));

        let mut again = LocalStore::open(dir.path());
        assert_eq!(again.get(keys::THEME), Some("dark"));
        let v: serde_json::Value = again.get_json("bestXiSettings").unwrap();
        assert_eq!(v["formation"], "4-3-3");
        again.remove(keys::THEME);
        assert_eq!(LocalStore::open(dir.path()).get(keys::THEME), None);

        // Prefill never replaces what is there.
        let mut s = LocalStore::open(dir.path());
        let added = s.prefill([("bestXiSettings".to_string(), "{}".to_string()), ("savedFormations".to_string(), "[]".to_string())]);
        assert_eq!(added, 1);
        assert_eq!(s.get("bestXiSettings"), Some(r#"{"formation":"4-3-3"}"#));
        assert_eq!(LocalStore::open(dir.path()).get("savedFormations"), Some("[]"));
        assert!(!dir.path().join("local-storage.json.tmp").exists());
    }
}
