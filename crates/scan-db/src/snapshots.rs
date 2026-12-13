//! Stored scans (port of apps/desktop/src/snapshots.ts): `<root>/<id>/scan.sqlite` (+
//! diagnostics.txt), with `<root>/index.json` listing them so the list does not have to open every
//! (100+ MB) scan.
//!
//! The store does no locking of its own: the desktop app keeps one behind a mutex.

use crate::error::{Error, Result};
use scoutreporter_core::desktop::bridge::{SnapshotInfo, SnapshotPatch, clean_snapshot_name};
use crate::ops::ImportResult;
use scoutreporter_core::scan::schema::ScanScope;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The database file in each snapshot folder.
pub const SCAN_FILE: &str = "scan.sqlite";

/// `^[A-Za-z0-9][A-Za-z0-9._-]{0,80}$`: ids that stay inside the store.
fn valid_id(id: &str) -> bool {
    let b = id.as_bytes();
    !b.is_empty()
        && b.len() <= 81
        && b[0].is_ascii_alphanumeric()
        && b[1..].iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

/// A snapshot id from its scan time: "2026-11-12T18-00-00Z" (file-name safe, sorts by time).
pub fn snapshot_id(scanned_at: &str, taken: &HashSet<String>) -> String {
    let mut base = scanned_at.replace(':', "-");
    // Drop the first fraction of a second (".123").
    if let Some(dot) = base.find('.') {
        let digits = base[dot + 1..].bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            base.replace_range(dot..dot + 1 + digits, "");
        }
    }
    let mut id = if valid_id(&base) {
        base.clone()
    } else {
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        format!("scan-{ms}")
    };
    let mut n = 2;
    while taken.contains(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// Remove a snapshot folder. Windows cannot delete a scan that is still open (being loaded into
/// the screens, or compared), which takes a second or two: retry meanwhile.
fn remove_dir(dir: &Path) -> Result<()> {
    let mut attempt = 0;
    loop {
        match fs::remove_dir_all(dir) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            Err(e) if attempt >= 20 => return Err(e.into()),
            Err(_) => {
                attempt += 1;
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

/// Write `value` as JSON with `indent` spaces through a temp file.
pub(crate) fn write_json_atomic(file: &Path, value: &impl Serialize, indent: usize) -> Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let indent = " ".repeat(indent);
    let mut out = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(&mut out, serde_json::ser::PrettyFormatter::with_indent(indent.as_bytes()));
    value.serialize(&mut ser)?;
    let mut tmp = file.as_os_str().to_owned();
    tmp.push(".tmp");
    fs::write(&tmp, out)?;
    fs::rename(&tmp, file)?;
    Ok(())
}

/// Options for [`SnapshotStore::add`].
#[derive(Clone, Debug, Default)]
pub struct AddOptions {
    /// The reader's diagnostics file, copied next to the scan as diagnostics.txt.
    pub diagnostics: Option<PathBuf>,
    /// The bundled sample scan.
    pub sample: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AddedSnapshot {
    pub snapshot: SnapshotInfo,
    /// Ids deleted to stay within the retention.
    pub deleted: Vec<String>,
}

pub struct SnapshotStore {
    pub root: PathBuf,
}

impl SnapshotStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        SnapshotStore { root: root.into() }
    }

    fn index_file(&self) -> PathBuf {
        self.root.join("index.json")
    }

    /// The folder of a snapshot. Errs for an id that could escape the store.
    pub fn dir(&self, id: &str) -> Result<PathBuf> {
        if !valid_id(id) {
            return Err(Error::invalid("Invalid snapshot id."));
        }
        Ok(self.root.join(id))
    }

    pub fn scan_file(&self, id: &str) -> Result<PathBuf> {
        Ok(self.dir(id)?.join(SCAN_FILE))
    }

    /// The index as stored; entries that are not snapshots are skipped, a missing or broken index
    /// is empty.
    fn read_index(&self) -> Vec<SnapshotInfo> {
        let Ok(text) = fs::read_to_string(self.index_file()) else { return Vec::new() };
        let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&text) else { return Vec::new() };
        items
            .into_iter()
            .filter_map(|v| serde_json::from_value::<SnapshotInfo>(v).ok())
            .filter(|s| valid_id(&s.id))
            .collect()
    }

    fn write_index(&self, list: &[SnapshotInfo]) -> Result<()> {
        write_json_atomic(&self.index_file(), &list, 1)
    }

    /// Stored scans, newest first (entries whose file is gone are dropped).
    pub fn list(&self) -> Vec<SnapshotInfo> {
        let mut list: Vec<SnapshotInfo> =
            self.read_index().into_iter().filter(|s| self.scan_file(&s.id).is_ok_and(|f| f.exists())).collect();
        list.sort_by(|a, b| b.scanned_at.cmp(&a.scanned_at));
        list
    }

    /// Move a finished scan database into the store and delete the oldest scans beyond `retention`.
    /// Starred scans are never deleted and do not count towards it. Returns the new snapshot and
    /// the ids that were deleted.
    pub fn add(
        &self,
        scan_file: &Path,
        scan: &ImportResult,
        retention: u32,
        opts: &AddOptions,
    ) -> Result<AddedSnapshot> {
        let (meta, counts) = (&scan.meta, scan.counts);
        let list = self.list();
        let taken: HashSet<String> = list.iter().map(|s| s.id.clone()).collect();
        let id = snapshot_id(&meta.scanned_at, &taken);
        let dir = self.dir(&id)?;
        fs::create_dir_all(&dir)?;
        fs::rename(scan_file, dir.join(SCAN_FILE))?;
        if let Some(diagnostics) = opts.diagnostics.as_deref().filter(|d| d.exists()) {
            fs::copy(diagnostics, dir.join("diagnostics.txt"))?;
        }

        let snapshot = SnapshotInfo {
            id,
            scanned_at: meta.scanned_at.clone(),
            game_date: meta.game_date.clone(),
            game: meta.game.clone(),
            game_version: meta.game_version.clone(),
            version_ok: meta.version_ok,
            manager: meta.manager.clone(),
            my_club: meta.my_club.clone(),
            players: counts.players,
            staff: counts.staff,
            database: meta.database.as_str().to_string(),
            sample: opts.sample,
            bytes: Some(scan.bytes),
            search_players: meta.search_players.filter(|&n| n > 0),
            search_staff: meta.search_staff.filter(|&n| n > 0),
            scope: meta.scope.filter(|s| matches!(s, ScanScope::Search | ScanScope::Club)),
            name: None,
            favorite: false,
        };
        let mut next = vec![snapshot.clone()];
        next.extend(list);
        next.sort_by(|a, b| b.scanned_at.cmp(&a.scanned_at));
        let mut deleted = Vec::new();
        let mut unstarred = 0;
        let keep: Vec<SnapshotInfo> = next
            .into_iter()
            .filter(|s| {
                if s.favorite {
                    return true;
                }
                unstarred += 1;
                if unstarred <= retention.max(1) {
                    return true;
                }
                deleted.push(s.id.clone());
                false
            })
            .collect();
        for old in &deleted {
            remove_dir(&self.dir(old)?)?;
        }
        self.write_index(&keep)?;
        Ok(AddedSnapshot { snapshot, deleted })
    }

    /// Rename or star a stored scan. Returns it as stored.
    pub fn update(&self, id: &str, patch: &SnapshotPatch) -> Result<SnapshotInfo> {
        let mut index = self.read_index();
        let Some(at) = index.iter().position(|s| s.id == id) else {
            return Err(Error::invalid("This scan is no longer stored."));
        };
        let next = &mut index[at];
        if let Some(name) = &patch.name {
            let name = clean_snapshot_name(name.as_deref().unwrap_or(""));
            next.name = (!name.is_empty()).then_some(name);
        }
        if let Some(favorite) = patch.favorite {
            next.favorite = favorite;
        }
        let next = next.clone();
        self.write_index(&index)?;
        Ok(next)
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        remove_dir(&self.dir(id)?)?;
        let index: Vec<SnapshotInfo> = self.read_index().into_iter().filter(|s| s.id != id).collect();
        self.write_index(&index)
    }
}
