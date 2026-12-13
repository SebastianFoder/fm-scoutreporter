//! Scout Reporter's scan databases, native only (port of packages/core/scan/db and the storage
//! parts of apps/desktop: db-ops.ts, snapshots.ts and the settings file of main.ts).
//!
//! A scan is a SQLite file (`scan.sqlite`) with the tables of
//! [`scoutreporter_core::scan::db_schema`]. The reader fills one the app created
//! ([`create_reader_db`]), the app finishes it ([`finish_reader_db`]), keeps it in a
//! [`SnapshotStore`], loads what the screens need ([`load_scan_file`]) and compares two of them
//! ([`GrowthCache`]).
//!
//! Everything is synchronous. In Electron this ran in its own process so the window never blocked;
//! here the desktop app runs it on a background thread. The types that hold state
//! ([`GrowthCache`], [`SnapshotStore`]) are `Send`; wrap them in a mutex to share them.

mod error;
pub mod growth;
pub mod ops;
pub mod read;
pub mod settings;
pub mod snapshots;
pub mod write;

pub use error::{Error, Result};
pub use growth::{PreparedGrowth, compare_scan_db_files, prepare_growth, query_growth};
pub use ops::{
    GrowthCache, ImportResult, create_reader_db, finish_reader_db, import_json_file, import_lines_file, load_scan_file, scan_meta,
};
pub use read::{all_players, all_staff, assert_scan_db, load_scan, read_scan_meta, scan_db_counts};
pub use settings::{load_settings, save_settings, write_settings};
pub use snapshots::{AddOptions, AddedSnapshot, SCAN_FILE, SnapshotStore, snapshot_id};
pub use write::{
    BULK_LOAD_PRAGMAS, ScanDbCounts, ScanDbWriter, create_scan_tables, finish_scan_db, import_scan_lines, scan_to_lines, write_scan_file,
};

use rusqlite::{Connection, OpenFlags};
use std::path::Path;

/// Open an existing scan database for queries.
pub fn open_scan_db(file: &Path) -> Result<Connection> {
    let db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    // Loading reads most of the person tables: through a memory map, and with a page cache that
    // holds the pages the queries visit more than once.
    db.execute_batch(write::MMAP_PRAGMA)?;
    db.execute_batch("PRAGMA cache_size = -65536;")?;
    Ok(db)
}

/// A scratch in-memory database (Growth's prepared comparison).
pub fn open_scratch_db() -> Result<Connection> {
    Ok(Connection::open_in_memory()?)
}

/// Create a new scan database to import into (the file must not exist yet).
pub fn create_scan_db(file: &Path) -> Result<Connection> {
    let db = Connection::open(file)?;
    db.execute_batch(BULK_LOAD_PRAGMAS)?;
    Ok(db)
}

/// Open a scan database the reader has just filled, to finish it (indexes, statistics) in bulk.
pub fn open_scan_db_for_finishing(file: &Path) -> Result<Connection> {
    let db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    db.execute_batch(BULK_LOAD_PRAGMAS)?;
    Ok(db)
}
