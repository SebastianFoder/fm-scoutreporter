//! scoutreporter-reader: reads the database of a running Football Manager 27 (or 26) from fm.exe's
//! memory, read-only, and writes it as a lines file (scan.ndjson, one JSON object per line) or a
//! scan database for the Scout Reporter desktop app.
//!
//!   scoutreporter-reader scan --out <dir> [--db men|women|both] [--only-search|--only-club] [--previous-exists] [--sqlite <file>]
//!   scoutreporter-reader version
//!
//! --only-search: keep only the people in FM's Player Search or Staff Search result, plus your own
//! club, instead of the whole database. Fails (no-search) when FM has no search result.
//! --only-club: keep only the managed club, including players loaned in and out.
//! --previous-exists: the app already has a scan to fall back on, so a thinned-out scan (too much
//! memory unreadable) is refused rather than stored.
//! --sqlite <file>: write the scan into this scan database (created empty, with its tables, by the
//! app) instead of scan.ndjson; `done` then names the database. With --also-lines (developer)
//! scan.ndjson is written too, to compare the two.
//! --force-retry (developer): do the snapshot retry even when memory read fine, to test it
//! (PERFORMANCE.md).
//!
//! Developer commands (plain text, see REPIN.md): probe-lists, probe-find, probe-chain, probe-peek,
//! probe-date.
//! Hidden: `create-db <file>` makes an empty scan database (the app's tables), for tests and
//! benchmarks of --sqlite.
//!
//! It reports on stdout as JSON lines, one object per line:
//!   {"type":"progress","phase":"scanning","progress":0.42}
//!   {"type":"log","message":"..."}
//!   {"type":"done","file":"...","players":51234,"staff":12000,"versionOk":true,"game":"FM27","gameVersion":"27.0.1.0"}
//!   {"type":"error","code":"not-running","message":"..."}
//! Exit codes: 0 done, 2 FM not running, 3 another scan is running, 4 no access (FM runs as
//! administrator), 5 save not loaded, 6 nothing found, 7 too much unreadable, 8 no search result
//! (with --only-search), 9 no managed club records (with --only-club), 64 usage, 1 other.
//!
//! It only ever asks Windows for read access to fm.exe; nothing is written to the game.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Mutex;

use scoutreporter_reader::json::JsonWriter;
use scoutreporter_reader::{DatabaseChoice, Progress, READER_VERSION, ScanError, ScanOptions, ScanScope, probe, sqlite, supported_versions};

static OUT: Mutex<()> = Mutex::new(());

/// One JSON line on stdout (Windows line ends, as the C# reader's Console.WriteLine).
fn emit(body: impl FnOnce(&mut JsonWriter)) {
    let mut j = JsonWriter::new();
    j.begin_obj();
    body(&mut j);
    j.end_obj();
    let _guard = OUT.lock();
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(j.bytes());
    let _ = out.write_all(if cfg!(windows) { b"\r\n" } else { b"\n" });
    let _ = out.flush();
}

fn log(message: &str) {
    emit(|w| {
        w.prop_str("type", Some("log"));
        w.prop_str("message", Some(message));
    });
}

fn progress(p: Progress) {
    emit(|w| {
        w.prop_str("type", Some("progress"));
        w.prop_str("phase", Some(p.phase));
        w.prop_f64("progress", p.progress);
    });
}

fn error(e: &ScanError) {
    emit(|w| {
        w.prop_str("type", Some("error"));
        w.prop_str("code", Some(e.code.as_str()));
        w.prop_str("message", Some(&e.message));
    });
}

fn usage() -> i32 {
    eprintln!(
        "Usage: scoutreporter-reader scan --out <dir> [--db men|women|both] [--only-search|--only-club] [--previous-exists] [--sqlite <file>] | version"
    );
    64
}

fn arg<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    let i = args.iter().position(|a| a == name)?;
    args.get(i + 1).map(String::as_str)
}

fn has(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn print_version() -> i32 {
    let supported = supported_versions();
    emit(|w| {
        w.prop_str("type", Some("version"));
        w.prop_str("version", Some(READER_VERSION));
        w.prop_str("supported", Some(&supported));
    });
    0
}

fn scan(args: &[String]) -> Result<i32, ScanError> {
    let out_dir = arg(args, "--out");
    let (only_search, only_club) = (has(args, "--only-search"), has(args, "--only-club"));
    let Some(out_dir) = out_dir.filter(|d| !d.trim().is_empty()) else { return Ok(usage()) };
    if only_search && only_club {
        return Ok(usage());
    }
    let opts = ScanOptions {
        out_dir: PathBuf::from(out_dir),
        db: match arg(args, "--db").unwrap_or("men").to_lowercase().as_str() {
            "women" => DatabaseChoice::Women,
            "both" => DatabaseChoice::Both,
            _ => DatabaseChoice::Men,
        },
        scope: if only_club {
            ScanScope::Club
        } else if only_search {
            ScanScope::Search
        } else {
            ScanScope::Full
        },
        previous_exists: has(args, "--previous-exists"),
        sqlite: arg(args, "--sqlite").map(PathBuf::from),
        force_retry: has(args, "--force-retry"),
        also_lines: has(args, "--also-lines"),
    };
    let done = scoutreporter_reader::scan(opts, progress, log)?;
    emit(|w| {
        w.prop_str("type", Some("done"));
        w.prop_str("file", Some(&done.file.to_string_lossy()));
        w.prop_i64("players", done.players as i64);
        w.prop_i64("staff", done.staff as i64);
        w.prop_bool("versionOk", done.version_ok);
        w.prop_str("game", done.game.as_deref());
        w.prop_str("gameVersion", done.game_version.as_deref());
        w.prop_i64("elapsedMs", done.elapsed_ms);
        // Milliseconds per step, in order: open, version, find, merge, read people, ...
        w.key("timings");
        w.begin_obj();
        for (step, ms) in &done.timings {
            w.prop_i64(step, *ms);
        }
        w.end_obj();
    });
    Ok(0)
}

/// Hidden: an empty scan database with the app's tables, for --sqlite tests and benchmarks.
fn create_db(args: &[String]) -> Result<i32, ScanError> {
    let Some(file) = args.get(1) else { return Ok(usage()) };
    sqlite::create_scan_db(file).map_err(ScanError::failed)?;
    Ok(0)
}

/// A scan that panics still ends with an `error` line ("failed"), as the C# reader reported any
/// unexpected exception; the release build then aborts. Written without `OUT`'s lock: the panic may
/// have happened while it was held.
fn report_panics() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let what = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unexpected error".into());
        let e = ScanError::failed(what);
        let mut j = JsonWriter::new();
        j.begin_obj();
        j.prop_str("type", Some("error"));
        j.prop_str("code", Some(e.code.as_str()));
        j.prop_str("message", Some(&e.message));
        j.end_obj();
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(j.bytes());
        let _ = out.write_all(if cfg!(windows) { b"\r\n" } else { b"\n" });
        let _ = out.flush();
        default(info);
    }));
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(|a| a.to_lowercase()).unwrap_or_default();
    if mode == "scan" {
        report_panics();
    }
    let outcome = match mode.as_str() {
        "scan" => scan(&args),
        "probe-lists" => probe::probe_lists(&args),
        "probe-find" => probe::probe_find(&args),
        "probe-chain" => probe::probe_chain(&args),
        "probe-peek" => probe::probe_peek(&args),
        "probe-date" => probe::probe_date(&args),
        "create-db" => create_db(&args),
        "version" => Ok(print_version()),
        _ => Ok(usage()),
    };
    let code = match outcome {
        Ok(64) if mode.starts_with("probe-") => usage(),
        Ok(code) => code,
        Err(e) => {
            error(&e);
            e.code.exit_code()
        }
    };
    ExitCode::from(code as u8)
}
