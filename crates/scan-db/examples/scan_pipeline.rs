//! The desktop app's whole-save scan pipeline, without the window (Rust version of
//! bench/ts/scan-pipeline.ts): create the empty scan database, run the reader into it (--sqlite),
//! finish it (indexes, statistics), then load what the screens get (DEFAULT_LOAD_SCOPE). Prints one
//! JSON line per run.
//!
//!   cargo run --release -p scoutreporter-scan-db --example scan_pipeline -- <reader.exe> <work dir> [runs]

use scoutreporter_core::desktop::bridge::DEFAULT_LOAD_SCOPE;
use scoutreporter_scan_db::{create_reader_db, finish_reader_db, load_scan_file};
use scoutreporter_scan_db::ScanDbCounts;
use serde::Serialize;
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

/// One run, in the TypeScript benchmark's field order.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    run: u32,
    create_ms: u64,
    reader_ms: u64,
    reader_own_ms: Value,
    finish_ms: u64,
    load_ms: u64,
    total_ms: u64,
    players: Value,
    staff: Value,
    loaded_players: usize,
    loaded_staff: usize,
    db_bytes: u64,
    counts: ScanDbCounts,
    timings: Value,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [exe, work, rest @ ..] = args.as_slice() else {
        eprintln!("usage: scan_pipeline <reader.exe> <work dir> [runs]");
        std::process::exit(2);
    };
    let runs: u32 = rest.first().and_then(|r| r.parse().ok()).unwrap_or(3);
    let work = PathBuf::from(work);
    std::fs::create_dir_all(&work).expect("work dir");
    let ms = |a: Instant, b: Instant| (b - a).as_millis() as u64;

    for run in 1..=runs {
        let filling = work.join("scan.sqlite.filling");
        let target = work.join("scan.sqlite");
        let _ = std::fs::remove_file(&target);
        let t0 = Instant::now();
        create_reader_db(&filling).expect("create the reader database");
        let t1 = Instant::now();
        let out = Command::new(exe)
            .args(["scan", "--out"])
            .arg(&work)
            .arg("--sqlite")
            .arg(&filling)
            .output()
            .expect("run the reader");
        let t2 = Instant::now();
        let stdout = String::from_utf8_lossy(&out.stdout);
        let Some(done) = stdout.lines().find(|l| l.contains(r#""type":"done""#)) else {
            let tail = |s: &str| s.chars().rev().take(2000).collect::<Vec<_>>().into_iter().rev().collect::<String>();
            eprintln!("{}\n{}", tail(&stdout), tail(&String::from_utf8_lossy(&out.stderr)));
            std::process::exit(1);
        };
        let res = finish_reader_db(&filling, &target).expect("finish the database");
        let t3 = Instant::now();
        let loaded = load_scan_file(&target, &DEFAULT_LOAD_SCOPE).expect("load the scan");
        let t4 = Instant::now();
        let d: Value = serde_json::from_str(done).expect("the reader's done line");
        let line = Line {
            run,
            create_ms: ms(t0, t1),
            reader_ms: ms(t1, t2),
            reader_own_ms: d["elapsedMs"].clone(),
            finish_ms: ms(t2, t3),
            load_ms: ms(t3, t4),
            total_ms: ms(t0, t4),
            players: d["players"].clone(),
            staff: d["staff"].clone(),
            loaded_players: loaded.players.len(),
            loaded_staff: loaded.staff.len(),
            db_bytes: std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0),
            counts: res.counts,
            timings: d["timings"].clone(),
        };
        println!("{}", serde_json::to_string(&line).expect("serialise"));
    }
}
