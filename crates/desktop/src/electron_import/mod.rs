//! The Electron app's settings, copied once into `local-storage.json` (Phase 4).
//!
//! The Electron app kept the web app's localStorage (weights, highlights, colours, formations,
//! shortlists, theme, Best XI, squad and backroom settings, ...) in Chromium's Local Storage:
//! `<user data>/Local Storage/leveldb`, the same folder the native app uses (`--user-data-dir`
//! included). On the first start the native app reads it ([`leveldb`], read only, no lock) and fills
//! in every key that is not set yet ([`LocalStore::prefill`]). Then it sets
//! [`keys::ELECTRON_IMPORT`] so this never runs again. If the folder cannot be read the app starts
//! with what it has (defaults), logs why and tries again on the next start; scans are not touched.
//!
//! Chromium's format: each item is a key `_<origin>\0<key>` with the key and the value both
//! starting with a format byte, 0 for UTF-16LE and 1 for Latin-1. `META:<origin>`,
//! `METAACCESS:<origin>` and `VERSION` are Chromium's own and are skipped.
//!
//! The origin: since desktop 0.3.0 the pages are at `scoutreporter://app` (apps/desktop/src/
//! app-origin.ts). Before that the window loaded them from the local server on a random port
//! (`http://127.0.0.1:<port>`), so every launch had empty storage and only the last launch's
//! changes are there. When there is nothing under `scoutreporter://app`, those of the most recently
//! written such origin are taken.

pub mod leveldb;

use std::path::Path;
use std::time::Instant;

use crate::store::{LocalStore, keys};

/// Where the pages have been since desktop 0.3.0.
pub const APP_ORIGIN: &str = "scoutreporter://app";

/// Keys not copied: CSV imports (the desktop app reads scans; old web versions kept whole CSVs
/// here) and the analytics opt-out (the native app has no analytics).
fn skipped(key: &str) -> bool {
    key.starts_with("imported") || key.starts_with("umami.")
}

/// The Electron app's Local Storage folder in `user_data`.
pub fn folder(user_data: &Path) -> std::path::PathBuf {
    user_data.join("Local Storage").join("leveldb")
}

/// Copy the Electron app's settings into `store` unless that ran before. Never fails: problems are
/// logged and the app goes on with what the store has.
pub fn import_once(user_data: &Path, store: &mut LocalStore) {
    if store.get(keys::ELECTRON_IMPORT).is_some() {
        return;
    }
    let dir = folder(user_data);
    let started = Instant::now();
    let found = match read(&dir) {
        Ok(found) => found,
        Err(e) => {
            eprintln!("[import] could not read the Electron app's settings in {}: {e}", dir.display());
            return;
        }
    };
    let (origin, mut items) = found.map_or_else(|| (None, Vec::new()), |f| (Some(f.origin), f.items));
    let total = items.len();
    items.push((keys::ELECTRON_IMPORT.to_string(), chrono::Utc::now().to_rfc3339()));
    let added = store.prefill(items).saturating_sub(1);
    match origin {
        Some(origin) => eprintln!(
            "[import] {added} of {total} settings from the Electron app ({origin}) in {} ms",
            started.elapsed().as_millis()
        ),
        None => eprintln!("[import] no Electron app settings found"),
    }
}

/// What the web app stored under one origin.
#[derive(Debug)]
pub struct Found {
    pub origin: String,
    /// Key and value, as localStorage strings.
    pub items: Vec<(String, String)>,
}

/// The web app's items in the Local Storage at `dir` (None when there are none).
pub fn read(dir: &Path) -> std::io::Result<Option<Found>> {
    Ok(pick(&leveldb::read_dir(dir)?))
}

/// The items of `scoutreporter://app`, else of the most recently written local server origin.
fn pick(entries: &leveldb::Entries) -> Option<Found> {
    // origin -> (newest sequence, items)
    let mut origins = std::collections::BTreeMap::<&str, (u64, Vec<(String, String)>)>::new();
    for (key, (seq, value)) in entries {
        let Some((origin, key)) = split_key(key) else { continue };
        let (Some(key), Some(value)) = (decode(key), decode(value)) else { continue };
        if skipped(&key) {
            continue;
        }
        let o = origins.entry(origin).or_default();
        o.0 = o.0.max(*seq);
        o.1.push((key, value));
    }
    let origin = if origins.contains_key(APP_ORIGIN) {
        APP_ORIGIN
    } else {
        origins
            .iter()
            .filter(|(o, _)| o.starts_with("http://127.0.0.1:") || o.starts_with("http://localhost:"))
            .max_by_key(|(_, (seq, _))| *seq)
            .map(|(o, _)| *o)?
    };
    let items = origins.remove(origin)?.1;
    Some(Found { origin: origin.to_string(), items })
}

/// `_<origin>\0<key>` into the origin and the encoded key.
fn split_key(key: &[u8]) -> Option<(&str, &[u8])> {
    let rest = key.strip_prefix(b"_")?;
    let nul = rest.iter().position(|&b| b == 0)?;
    Some((std::str::from_utf8(&rest[..nul]).ok()?, &rest[nul + 1..]))
}

/// A Local Storage string: format byte 0 then UTF-16LE, or 1 then Latin-1.
fn decode(b: &[u8]) -> Option<String> {
    let (&format, rest) = b.split_first()?;
    match format {
        0 if rest.len() % 2 == 0 => {
            let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
            Some(String::from_utf16_lossy(&units))
        }
        1 => Some(rest.iter().map(|&b| char::from(b)).collect()),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
