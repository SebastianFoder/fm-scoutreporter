//! The desktop settings file (the pure part of apps/desktop/src/main.ts): `<user data>/settings.json`,
//! read leniently, written with 2-space indentation like before.

use crate::error::Result;
use crate::snapshots::write_json_atomic;
use scoutreporter_core::desktop::bridge::{DesktopSettings, normalise_settings, patch_settings};
use serde_json::Value;
use std::fs;
use std::path::Path;

/// The settings in `file`, normalised; the defaults when it is missing or unreadable.
pub fn load_settings(file: &Path) -> DesktopSettings {
    let value = fs::read_to_string(file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
    normalise_settings(&value)
}

/// Write `settings` to `file` (creating its folder).
pub fn write_settings(file: &Path, settings: &DesktopSettings) -> Result<()> {
    write_json_atomic(file, settings, 2)
}

/// Apply `patch` (an object from the screens; unknown fields are dropped, values clamped) to
/// `current`, write the result to `file` and return it.
pub fn save_settings(file: &Path, current: &DesktopSettings, patch: &Value) -> Result<DesktopSettings> {
    let next = patch_settings(current, patch);
    write_settings(file, &next)?;
    Ok(next)
}
