//! The scan database work the desktop app does (port of apps/desktop/src/db-ops.ts): import the
//! reader's lines file (or the sample scan) into a new scan.sqlite, finish the database the reader
//! filled, load what the screens need, and compare two scans.

use crate::error::{Error, Result};
use crate::growth::{PreparedGrowth, prepare_growth, query_growth};
use crate::read::{assert_scan_db, load_scan, read_scan_meta};
use crate::write::{ScanDbCounts, create_scan_tables, finish_scan_db, import_scan_lines, write_scan_file};
use crate::{create_scan_db, open_scan_db, open_scan_db_for_finishing, open_scratch_db};
use rusqlite::{Connection, OptionalExtension};
use scoutreporter_core::desktop::bridge::{GrowthPage, GrowthQuery, LoadScope, LoadedScan};
use scoutreporter_core::scan::schema::{SCAN_SCHEMA_VERSION, ScanMeta, parse_scan_file};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{BufReader, ErrorKind};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportResult {
    pub meta: ScanMeta,
    pub counts: ScanDbCounts,
    /// Size of the finished file.
    pub bytes: u64,
}

fn remove_file_if_exists(file: &Path) -> Result<()> {
    match fs::remove_file(file) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// `<target>.tmp`.
fn tmp_path(target: &Path) -> PathBuf {
    let mut s = target.as_os_str().to_owned();
    s.push(".tmp");
    PathBuf::from(s)
}

/// Build `target` through a temp file, so a failed import never leaves a half-written database.
fn build_db(target: &Path, fill: impl FnOnce(&Connection) -> Result<(ScanMeta, ScanDbCounts)>) -> Result<ImportResult> {
    let tmp = tmp_path(target);
    remove_file_if_exists(&tmp)?;
    let db = create_scan_db(&tmp)?;
    let result = fill(&db);
    drop(db);
    let (meta, counts) = match result {
        Ok(r) => r,
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
    };
    fs::rename(&tmp, target)?;
    Ok(ImportResult { meta, counts, bytes: fs::metadata(target)?.len() })
}

/// Import the reader's lines file (scan.ndjson). `on_progress` gets the share of the file read (0..1).
pub fn import_lines_file(source: &Path, target: &Path, mut on_progress: impl FnMut(f64)) -> Result<ImportResult> {
    let total = fs::metadata(source)?.len().max(1);
    build_db(target, |db| {
        let file = fs::File::open(source)?;
        import_scan_lines(db, BufReader::with_capacity(1 << 20, file), |bytes| on_progress((bytes as f64 / total as f64).min(1.0)))
    })
}

/// Import a whole-file JSON scan (the bundled sample scan).
pub fn import_json_file(source: &Path, target: &Path) -> Result<ImportResult> {
    build_db(target, |db| {
        let scan = parse_scan_file(&fs::read_to_string(source)?)?;
        let counts = write_scan_file(db, &scan)?;
        Ok((scan.meta, counts))
    })
}

fn with_db<T>(file: &Path, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
    if !file.exists() {
        return Err(Error::invalid("This scan's file is missing. It may have been deleted."));
    }
    let db = open_scan_db(file)?;
    assert_scan_db(&db)?;
    f(&db)
}

pub fn scan_meta(file: &Path) -> Result<ScanMeta> {
    with_db(file, read_scan_meta)
}

pub fn load_scan_file(file: &Path, scope: &LoadScope) -> Result<LoadedScan> {
    with_db(file, |db| load_scan(db, scope))
}

/// The last compared pair of scans: joining two full databases takes a couple of seconds, so it is
/// done once per pair, and the Growth screen's filters then query the prepared table.
#[derive(Default)]
pub struct GrowthCache {
    entry: Option<(String, Connection, PreparedGrowth)>,
}

impl GrowthCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Growth between two stored scans (either order), filtered, sorted and paged.
    pub fn compare(&mut self, file: &Path, other_file: &Path, query: &GrowthQuery) -> Result<GrowthPage> {
        for f in [file, other_file] {
            if !f.exists() {
                return Err(Error::invalid("A scan's file is missing. It may have been deleted."));
            }
            with_db(f, |_| Ok(()))?; // a readable scan database of this version
        }
        // Same pair either way round; a changed file (same path, new scan) is a new pair.
        let mut parts = Vec::new();
        for f in [file, other_file] {
            let modified = fs::metadata(f)?.modified()?;
            let ns = modified.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
            parts.push(format!("{}@{ns}", f.display()));
        }
        parts.sort();
        let key = parts.join("|");
        if self.entry.as_ref().is_none_or(|(k, _, _)| *k != key) {
            self.entry = None;
            let db = open_scratch_db()?;
            let prepared = prepare_growth(&db, file, other_file)?;
            self.entry = Some((key, db, prepared));
        }
        let (_, db, prepared) = self.entry.as_ref().expect("prepared above");
        query_growth(db, prepared, query)
    }

    /// Drop the prepared comparison.
    pub fn clear(&mut self) {
        self.entry = None;
    }
}

/// The empty database the reader fills itself (`--sqlite`): only the tables, defined here once. A
/// file left from an earlier scan is replaced.
pub fn create_reader_db(file: &Path) -> Result<()> {
    remove_file_if_exists(file)?;
    let db = create_scan_db(file)?;
    create_scan_tables(&db)
}

/// Turn the database the reader filled (`source`, see [`create_reader_db`]) into `target`: check it
/// is a scan of this format, add the indexes and statistics, and move it into place. A source that
/// fails the checks is deleted.
pub fn finish_reader_db(source: &Path, target: &Path) -> Result<ImportResult> {
    let finish = || -> Result<(ScanMeta, ScanDbCounts)> {
        let db = open_scan_db_for_finishing(source)?;
        assert_scan_db(&db)?;
        let version: Option<String> =
            db.query_row("SELECT value FROM meta WHERE key = 'schemaVersion'", [], |r| r.get(0)).optional()?;
        if version.as_deref().and_then(|v| v.trim().parse::<u32>().ok()) != Some(SCAN_SCHEMA_VERSION) {
            let shown = version.unwrap_or_else(|| "undefined".into());
            return Err(Error::invalid(format!(
                "Scan format version {shown} is not supported (expected {SCAN_SCHEMA_VERSION})."
            )));
        }
        let meta = read_scan_meta(&db)?;
        Ok((meta, finish_scan_db(&db)?))
    };
    let (meta, counts) = match finish() {
        Ok(r) => r,
        Err(e) => {
            let _ = fs::remove_file(source);
            return Err(e);
        }
    };
    fs::rename(source, target)?;
    Ok(ImportResult { meta, counts, bytes: fs::metadata(target)?.len() })
}
