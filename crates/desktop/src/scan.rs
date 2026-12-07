//! A scan, start to finish (port of doScan and loadSample in apps/desktop/src/main.ts), without the
//! window: create an empty scan database, let the reader fill it while it reads FM (in this
//! process, on the calling thread), add the indexes, and keep it as a stored scan.
//!
//! Scan search (and F9) keeps FM's search result and your club, Scan club keeps your club and its
//! loans, Scan save keeps the whole save. With a real scan stored already, a thinned-out scan (too
//! much memory unreadable even after the reader's snapshot retry) is refused rather than stored.

use std::fs;
use std::io::Write;
use std::time::Instant;

use scoutreporter_core::desktop::bridge::{DesktopSettings, ScanOutcome, ScanProgress};
use scoutreporter_core::scan::schema::ScanDatabase;
use scoutreporter_reader::{DatabaseChoice, Progress, ScanError, ScanOptions, ScanScope, ScanSummary};
use scoutreporter_scan_db::{AddOptions, SnapshotStore, create_reader_db, finish_reader_db, import_json_file};

use crate::paths::AppPaths;

/// Share of the progress bar for reading FM (and writing the database); finishing it takes the rest.
pub const READ_SHARE: f64 = 0.95;

/// The bundled sample scan ("Load sample scan").
pub const SAMPLE_SCAN: &str = include_str!("../../../packages/core/fixtures/scan-sample.json");

/// What reads FM: the reader library, or a stand-in in tests.
pub trait Reader: Sync {
    fn scan(
        &self,
        opts: ScanOptions,
        progress: &mut (dyn FnMut(Progress) + Send),
        log: &mut dyn FnMut(&str),
    ) -> Result<ScanSummary, ScanError>;
}

/// The running Football Manager, read in this process.
pub struct FmReader;

impl Reader for FmReader {
    fn scan(
        &self,
        opts: ScanOptions,
        progress: &mut (dyn FnMut(Progress) + Send),
        log: &mut dyn FnMut(&str),
    ) -> Result<ScanSummary, ScanError> {
        scoutreporter_reader::scan(opts, progress, log)
    }
}

/// "search" (also anything unknown, like the bridge), "club" or "full".
pub fn parse_scope(scope: &str) -> ScanScope {
    match scope {
        "full" => ScanScope::Full,
        "club" => ScanScope::Club,
        _ => ScanScope::Search,
    }
}

pub fn database_choice(db: ScanDatabase) -> DatabaseChoice {
    match db {
        ScanDatabase::Men => DatabaseChoice::Men,
        ScanDatabase::Women => DatabaseChoice::Women,
        ScanDatabase::Both => DatabaseChoice::Both,
    }
}

/// "1.23 s" or "456 ms".
pub fn ms(n: f64) -> String {
    if n >= 1000.0 { format!("{:.2} s", n / 1000.0) } else { format!("{} ms", n.round() as i64) }
}

fn elapsed_ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

fn failed(code: &str, message: String, log: Vec<String>) -> ScanOutcome {
    ScanOutcome::Failed { code: code.to_string(), message, log }
}

/// Run one scan and store it. `on_progress` gets the reader's progress scaled to [`READ_SHARE`],
/// then "importing" while the database is finished.
pub fn run_scan(
    paths: &AppPaths,
    settings: &DesktopSettings,
    scope: ScanScope,
    reader: &dyn Reader,
    on_progress: &(dyn Fn(ScanProgress) + Sync),
) -> ScanOutcome {
    let work_dir = paths.work_dir();
    if let Err(e) = fs::create_dir_all(&work_dir) {
        return failed("failed", format!("The scan failed: {e}"), Vec::new());
    }
    let store = SnapshotStore::new(paths.scans());
    // With a real scan stored already, a thinned-out scan is refused rather than stored.
    let previous_exists = store.list().iter().any(|s| !s.sample);
    let started = Instant::now();
    // The reader writes the scan database itself, while it reads: the app makes it empty, with the
    // tables.
    let target = work_dir.join("scan.sqlite");
    let filling = work_dir.join("scan.sqlite.filling");
    let mut log: Vec<String> = Vec::new();

    let run = create_reader_db(&filling).map_err(ScanError::failed).and_then(|()| {
        let opts = ScanOptions {
            out_dir: work_dir.clone(),
            db: database_choice(settings.database),
            scope,
            previous_exists,
            sqlite: Some(filling.clone()),
            ..Default::default()
        };
        let mut progress = |p: Progress| on_progress(ScanProgress { phase: p.phase.to_string(), progress: p.progress * READ_SHARE });
        reader.scan(opts, &mut progress, &mut |line: &str| log.push(line.to_string()))
    });
    let reader_ms = elapsed_ms(started);

    let summary = match run {
        Ok(s) => s,
        Err(e) => {
            let _ = fs::remove_file(&filling);
            return failed(e.code.as_str(), e.message, log);
        }
    };
    on_progress(ScanProgress { phase: "importing".into(), progress: READ_SHARE });
    let finish_started = Instant::now();
    let stored = finish_reader_db(&summary.file, &target).and_then(|imported| {
        // How long the app's part took, next to the reader's own steps in diagnostics.txt.
        let timing = format!("App: reader {} (start to finish), indexes {}", ms(reader_ms), ms(elapsed_ms(finish_started)));
        let diagnostics = work_dir.join("diagnostics.txt");
        if let Ok(mut f) = fs::OpenOptions::new().append(true).open(&diagnostics) {
            let _ = write!(f, "\n{timing}\n");
        }
        let added = store.add(&target, &imported, settings.retention, &AddOptions { diagnostics: Some(diagnostics), sample: false })?;
        Ok((added.snapshot, timing))
    });
    match stored {
        Ok((snapshot, timing)) => {
            log.push(format!("{timing}, total {}", ms(elapsed_ms(started))));
            ScanOutcome::Ok { snapshot, log }
        }
        Err(e) => {
            let _ = fs::remove_file(&target);
            failed("failed", format!("The scan could not be stored: {e}"), log)
        }
    }
}

/// Store the bundled sample scan as a scan database ("Load sample scan").
pub fn load_sample(paths: &AppPaths, settings: &DesktopSettings) -> ScanOutcome {
    let result = (|| -> Result<_, String> {
        let work_dir = paths.work_dir();
        fs::create_dir_all(&work_dir).map_err(|e| e.to_string())?;
        let source = work_dir.join("scan-sample.json");
        fs::write(&source, SAMPLE_SCAN).map_err(|e| e.to_string())?;
        let target = work_dir.join("sample.sqlite");
        let imported = import_json_file(&source, &target);
        let _ = fs::remove_file(&source);
        let imported = imported.map_err(|e| e.to_string())?;
        let store = SnapshotStore::new(paths.scans());
        let added = store
            .add(&target, &imported, settings.retention, &AddOptions { diagnostics: None, sample: true })
            .map_err(|e| e.to_string())?;
        Ok(added.snapshot)
    })();
    match result {
        Ok(snapshot) => ScanOutcome::Ok { snapshot, log: vec!["Loaded the sample scan.".into()] },
        Err(e) => failed("failed", format!("The sample scan could not be loaded: {e}"), Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scoutreporter_reader::ErrorCode;
    use scoutreporter_core::desktop::bridge::DEFAULT_DESKTOP_SETTINGS;
    use scoutreporter_core::scan::schema::{ScanFile, parse_scan_file};
    use scoutreporter_scan_db::{create_scan_db, scan_meta, write_scan_file};
    use std::sync::Mutex;

    fn sample() -> ScanFile {
        parse_scan_file(SAMPLE_SCAN).unwrap()
    }

    /// Fills the tables the app created, as the reader does (it does not create them): the rows are
    /// built in a scratch database with the app's writer, then copied over.
    fn fill_like_the_reader(db: &rusqlite::Connection, scan: &ScanFile) {
        let scratch = tempfile::tempdir().unwrap();
        let file = scratch.path().join("rows.sqlite");
        write_scan_file(&create_scan_db(&file).unwrap(), scan).unwrap();
        db.execute("ATTACH DATABASE ? AS src", [file.to_string_lossy()]).unwrap();
        db.execute_batch(
            "INSERT INTO meta SELECT * FROM src.meta; INSERT INTO club SELECT * FROM src.club;
             INSERT INTO nation SELECT * FROM src.nation; INSERT INTO player SELECT * FROM src.player;
             INSERT INTO staff SELECT * FROM src.staff; DETACH DATABASE src;",
        )
        .unwrap();
    }

    /// Fills the database the app created, like the reader's `--sqlite`.
    struct FakeReader {
        scanned_at: &'static str,
        scope: Option<&'static str>,
        error: Option<ScanError>,
        seen: Mutex<Option<ScanOptions>>,
    }

    impl FakeReader {
        fn ok(scanned_at: &'static str) -> Self {
            FakeReader { scanned_at, scope: None, error: None, seen: Mutex::new(None) }
        }
    }

    impl Reader for FakeReader {
        fn scan(
            &self,
            opts: ScanOptions,
            progress: &mut (dyn FnMut(Progress) + Send),
            log: &mut dyn FnMut(&str),
        ) -> Result<ScanSummary, ScanError> {
            *self.seen.lock().unwrap() = Some(opts.clone());
            progress(Progress { phase: "memory", progress: 0.5 });
            log("Steps: open 1");
            if let Some(e) = &self.error {
                return Err(e.clone());
            }
            let file = opts.sqlite.clone().expect("the app asks for the scan database");
            assert!(file.exists(), "the app creates the database before the reader runs");
            let mut scan = sample();
            scan.meta.scanned_at = self.scanned_at.into();
            if let Some(scope) = self.scope {
                scan.meta.scope = serde_json::from_value(serde_json::json!(scope)).unwrap();
            }
            fill_like_the_reader(&rusqlite::Connection::open(&file).unwrap(), &scan);
            Ok(ScanSummary {
                file,
                players: scan.players.len(),
                staff: scan.staff.len(),
                version_ok: true,
                game: Some("FM27".into()),
                game_version: None,
                elapsed_ms: 1,
                timings: vec![],
            })
        }
    }

    #[test]
    fn a_scan_is_read_into_the_database_finished_and_stored() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(dir.path());
        let progress = Mutex::new(Vec::new());
        let reader = FakeReader::ok("2026-11-12T18:00:00Z");
        let outcome = run_scan(&paths, &DEFAULT_DESKTOP_SETTINGS, ScanScope::Search, &reader, &|p| progress.lock().unwrap().push(p));
        let ScanOutcome::Ok { snapshot, log } = outcome else { panic!("{outcome:?}") };
        assert_eq!(snapshot.id, "2026-11-12T18-00-00Z");
        assert_eq!(snapshot.players, sample().players.len() as u64);
        let file = paths.scans().join(&snapshot.id).join("scan.sqlite");
        assert_eq!(scan_meta(&file).unwrap().scanned_at, "2026-11-12T18:00:00Z");
        assert!(!paths.work_dir().join("scan.sqlite.filling").exists());
        assert!(log.iter().any(|l| l.starts_with("Steps:")));
        assert!(log.last().unwrap().starts_with("App: reader "), "{log:?}");
        let progress = progress.into_inner().unwrap();
        assert_eq!(progress[0], ScanProgress { phase: "memory".into(), progress: 0.5 * READ_SHARE });
        assert_eq!(progress.last().unwrap().phase, "importing");
        let seen = reader.seen.lock().unwrap().clone().unwrap();
        assert_eq!(seen.scope, ScanScope::Search);
        assert!(!seen.previous_exists, "nothing stored yet");
        assert_eq!(seen.out_dir, paths.work_dir());

        // With a real scan stored, the next one says so (a thinned-out scan is then refused).
        let reader = FakeReader::ok("2026-11-13T18:00:00Z");
        assert!(matches!(run_scan(&paths, &DEFAULT_DESKTOP_SETTINGS, ScanScope::Full, &reader, &|_| {}), ScanOutcome::Ok { .. }));
        assert!(reader.seen.lock().unwrap().as_ref().unwrap().previous_exists);
    }

    #[test]
    fn a_failed_scan_reports_the_readers_error_and_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(dir.path());
        let reader = FakeReader {
            error: Some(ScanError::new(ErrorCode::NoSearch, "Football Manager has no search result to read.")),
            ..FakeReader::ok("2026-11-12T18:00:00Z")
        };
        let outcome = run_scan(&paths, &DEFAULT_DESKTOP_SETTINGS, ScanScope::Search, &reader, &|_| {});
        let ScanOutcome::Failed { code, message, log } = outcome else { panic!() };
        assert_eq!(code, "no-search");
        assert!(message.contains("no search result"));
        assert_eq!(log, vec!["Steps: open 1".to_string()]);
        assert!(!paths.work_dir().join("scan.sqlite.filling").exists());
        assert!(SnapshotStore::new(paths.scans()).list().is_empty());
    }

    #[test]
    fn a_search_scan_is_stored_as_one() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(dir.path());
        let reader = FakeReader { scope: Some("search"), ..FakeReader::ok("2026-11-12T18:00:00Z") };
        let ScanOutcome::Ok { snapshot, .. } = run_scan(&paths, &DEFAULT_DESKTOP_SETTINGS, ScanScope::Search, &reader, &|_| {}) else {
            panic!()
        };
        assert_eq!(snapshot.scope, Some(scoutreporter_core::desktop::bridge::ScanScope::Search));
    }

    #[test]
    fn the_sample_scan_is_stored_and_marked() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(dir.path());
        let ScanOutcome::Ok { snapshot, log } = load_sample(&paths, &DEFAULT_DESKTOP_SETTINGS) else { panic!() };
        assert!(snapshot.sample);
        assert_eq!(snapshot.players, sample().players.len() as u64);
        assert!(snapshot.bytes.unwrap() > 0);
        assert_eq!(log, vec!["Loaded the sample scan.".to_string()]);
        assert!(!paths.work_dir().join("scan-sample.json").exists());
        // A sample scan does not count as an earlier scan to fall back on.
        let reader = FakeReader::ok("2026-11-12T18:00:00Z");
        run_scan(&paths, &DEFAULT_DESKTOP_SETTINGS, ScanScope::Search, &reader, &|_| {});
        assert!(!reader.seen.lock().unwrap().as_ref().unwrap().previous_exists);
    }

    #[test]
    fn scopes_and_times() {
        assert_eq!(parse_scope("full"), ScanScope::Full);
        assert_eq!(parse_scope("club"), ScanScope::Club);
        assert_eq!(parse_scope("search"), ScanScope::Search);
        assert_eq!(parse_scope("anything"), ScanScope::Search);
        assert_eq!(ms(456.4), "456 ms");
        assert_eq!(ms(1234.0), "1.23 s");
        assert_eq!(database_choice(ScanDatabase::Women), DatabaseChoice::Women);
    }
}
