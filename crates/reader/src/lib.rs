//! Scout Reporter's reader: reads the database of a running Football Manager 27 (or 26) from
//! fm.exe's memory, read-only, and writes it as a lines file (scan.ndjson, one JSON object per line)
//! or into a scan database. Adapted from FMSuperScout (MIT, see LICENSE-FMSuperScout and
//! UPSTREAM.md).
//!
//! The desktop app calls [`scan`] in-process; the `scoutreporter-reader` binary wraps the same call
//! with the JSON-lines protocol on stdout (see README.md). It only ever asks Windows for read access
//! to fm.exe; nothing is written to the game.

pub mod date;
pub mod decode;
pub mod diagnostics;
pub mod dump_writer;
pub mod error;
pub mod fields;
pub mod json;
pub mod mem;
pub mod person;
pub mod platform;
pub mod probe;
pub mod scanner;
pub mod sqlite;
pub mod util;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub use error::{ErrorCode, ScanError};
pub use scanner::{DatabaseChoice, ScanResult, ScanScope};

use crate::date::DateTime;
use crate::platform::GameProcess;
use crate::sqlite::SqliteWriter;
use crate::util::StepTimer;

/// The reader's version (the workspace version).
pub const READER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The FM versions the offsets are verified on: "FM27 27.0, 27.1, 27.2; FM26 26.3".
pub fn supported_versions() -> String {
    fields::ALL.iter().map(|f| format!("{} {}", f.game, f.supported_version())).collect::<Vec<_>>().join("; ")
}

/// What to scan and where to write it.
#[derive(Debug, Clone, Default)]
pub struct ScanOptions {
    /// Folder for scan.ndjson and diagnostics.txt (created when missing).
    pub out_dir: PathBuf,
    /// Which half of the database to keep (`--db`).
    pub db: DatabaseChoice,
    /// The whole save, FM's search result and your club (`--only-search`), or your club (`--only-club`).
    pub scope: ScanScope,
    /// The caller has a scan to fall back on, so a thinned-out scan (too much memory unreadable) is
    /// refused rather than stored (`--previous-exists`).
    pub previous_exists: bool,
    /// Write into this scan database (created empty, with its tables, by the caller) instead of
    /// scan.ndjson (`--sqlite`).
    pub sqlite: Option<PathBuf>,
    /// Developer: do the snapshot retry even when memory read fine (`--force-retry`).
    pub force_retry: bool,
    /// Developer: with `sqlite`, write scan.ndjson too, to compare the two (`--also-lines`).
    pub also_lines: bool,
}

/// How far the scan is: `phase` is "memory", "clubs", "people" or "writing"; `progress` 0..1
/// (rounded to 3 decimals).
#[derive(Debug, Clone, Copy)]
pub struct Progress<'a> {
    pub phase: &'a str,
    pub progress: f64,
}

/// What a finished scan reports (the reader's `done` line).
#[derive(Debug, Clone)]
pub struct ScanSummary {
    /// The file written: scan.ndjson, or the scan database.
    pub file: PathBuf,
    pub players: usize,
    pub staff: usize,
    pub version_ok: bool,
    pub game: Option<String>,
    pub game_version: Option<String>,
    /// Time spent scanning (before writing), in milliseconds.
    pub elapsed_ms: i64,
    /// Milliseconds per step, in order (open, version, find, merge, ..., diagnostics, write).
    pub timings: Vec<(String, i64)>,
}

const NO_ACCESS_MESSAGE: &str = "Football Manager is running as administrator, so the reader may not read it. \
     Start Football Manager normally (not as administrator), or run Scout Reporter as administrator too.";

/// The running Football Manager, opened for reading. Errors as the scan reports them.
pub fn open_fm() -> Result<GameProcess, ScanError> {
    let (pid, denied) = platform::find_fm();
    let Some(pid) = pid else {
        // An fm.exe we may not open is almost always FM running as administrator.
        if denied {
            return Err(ScanError::new(ErrorCode::NoAccess, NO_ACCESS_MESSAGE));
        }
        return Err(ScanError::new(ErrorCode::NotRunning, "Football Manager is not running. Start it, load your save and try again."));
    };
    GameProcess::open(pid).map_err(|code| {
        if code == 5 {
            ScanError::new(ErrorCode::NoAccess, NO_ACCESS_MESSAGE)
        } else {
            ScanError::failed(format!("cannot open fm.exe (pid {pid})"))
        }
    })
}

/// Read the running FM and write the scan. One scan at a time, across processes (the named mutex
/// `Local\ScoutReporter-reader-scan`): a second one fails with [`ErrorCode::Busy`].
///
/// `progress` is called from the scan's threads (at most every 500 ms per phase); `log` from the
/// calling thread, with the lines the reader binary prints as `log` lines.
pub fn scan(opts: ScanOptions, progress: impl FnMut(Progress) + Send, mut log: impl FnMut(&str)) -> Result<ScanSummary, ScanError> {
    let progress = Mutex::new(progress);
    let report = |phase: &str, p: f64| {
        // As a lock held by another thread was skipped before: never wait for it.
        if let Ok(mut f) = progress.try_lock() {
            f(Progress { phase, progress: scanner::round_progress(p) });
        }
    };
    let report_ref: &(dyn Fn(&str, f64) + Sync) = &report;

    std::fs::create_dir_all(&opts.out_dir).map_err(ScanError::failed)?;
    let mut target = opts.out_dir.join(dump_writer::FILE_NAME);

    // One scan at a time.
    let gate = match platform::ScanMutex::try_acquire() {
        Ok(Some(g)) => g,
        Ok(None) => return Err(ScanError::new(ErrorCode::Busy, "A scan is already running.")),
        Err(e) => return Err(ScanError::failed(e)),
    };

    let game = open_fm()?;
    log(&format!("Scout Reporter reader {READER_VERSION}: fm.exe pid {}", game.pid));

    // A whole-save scan into the scan database is written while the people are read.
    let sqlite = opts.sqlite.as_ref().map(|p| p.to_string_lossy().into_owned());
    let mut streamed = match &sqlite {
        Some(path) if opts.scope == ScanScope::Full => {
            let mut w = SqliteWriter::open(path).map_err(ScanError::failed)?;
            w.begin().map_err(ScanError::failed)?;
            Some(w)
        }
        _ => None,
    };
    let mut result = {
        let mut scanner = scanner::Scanner::new(&game, opts.db, report_ref, opts.scope);
        scanner.force_retry = opts.force_retry;
        scanner.sink = streamed.as_ref().map(|w| w as &dyn sqlite::PersonSink);
        scanner.run()?
    };
    let mut steps = StepTimer::new();
    for line in &result.log {
        log(line);
    }
    if let Err(e) = diagnostics::write_diagnostics(&opts.out_dir.join("diagnostics.txt"), &result, READER_VERSION) {
        log(&format!("Could not write diagnostics.txt: {e}")); // best effort, but say so
    }
    let previous = target.exists() || opts.previous_exists;
    if opts.scope != ScanScope::Full {
        let before = result.log.len();
        result.keep_only(opts.scope);
        for line in &result.log[before..] {
            log(line);
        }
    }
    if let Some(error) = dump_writer::check(&result, previous, opts.scope) {
        log(&format!("Steps: {}", StepTimer::format(&result.timings)));
        return Err(error);
    }
    steps.lap(&mut result.timings, "diagnostics");

    report("writing", 0.95);
    let scanned_at = DateTime::utc_now();
    let write_lines = |path: &Path, result: &ScanResult| {
        dump_writer::write_file(path, result, READER_VERSION, opts.db, scanned_at).map_err(ScanError::failed)
    };
    if let Some(path) = &sqlite {
        let meta = dump_writer::meta_json(&result, READER_VERSION, opts.db, scanned_at);
        match &mut streamed {
            Some(w) => w.finish(meta).map_err(ScanError::failed)?,
            None => SqliteWriter::open(path).and_then(|mut w| w.write(&result.players, &result.staff, meta)).map_err(ScanError::failed)?,
        }
        // The lines file as well, to compare the two.
        if opts.also_lines {
            write_lines(&target, &result)?;
        }
        target = PathBuf::from(path);
    } else {
        write_lines(&target, &result)?;
    }
    steps.lap(&mut result.timings, "write");
    log(&format!("Steps: {}", StepTimer::format(&result.timings)));
    if !result.version_ok {
        log(&diagnostics::repin_hint(&result));
    }
    // The caller goes on as soon as it has the summary: by then the database is closed and the next
    // scan may start.
    drop(streamed);
    drop(gate);
    Ok(ScanSummary {
        file: target,
        players: result.players.len(),
        staff: result.staff.len(),
        version_ok: result.version_ok,
        game: result.game,
        game_version: result.game_version,
        elapsed_ms: result.elapsed_ms,
        timings: result.timings,
    })
}

#[cfg(test)]
mod tests;
