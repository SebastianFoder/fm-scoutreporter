//! Port of the scan database and snapshot parts of apps/desktop/src/desktop.test.ts, plus the
//! settings file.

use scoutreporter_core::desktop::bridge::{
    DEFAULT_DESKTOP_SETTINGS, DEFAULT_LOAD_SCOPE, GrowthQuery, SNAPSHOT_NAME_MAX, SnapshotPatch,
};
use scoutreporter_core::scan::growth::{GrowthSort, SortDir};
use scoutreporter_core::scan::schema::{ScanFile, ScanPlayer, ScanScope, ScanStaff, parse_scan_file};
use scoutreporter_scan_db::*;
use serde_json::json;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn sample_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/core/fixtures/scan-sample.json")
}

fn sample() -> ScanFile {
    parse_scan_file(&fs::read_to_string(sample_file()).unwrap()).unwrap()
}

/// The reader's lines file for a scan, with a given scan time.
fn write_lines(dir: &Path, scanned_at: &str, scan: &ScanFile) -> PathBuf {
    let file = dir.join(format!("scan-{}.ndjson", scanned_at.replace(':', "")));
    let mut scan = scan.clone();
    scan.meta.scanned_at = scanned_at.into();
    fs::write(&file, scan_to_lines(&scan).collect::<Vec<_>>().join("\n") + "\n").unwrap();
    file
}

/// A scan database built from a lines file, as after a scan.
fn imported_scan(dir: &Path, scanned_at: &str, scan: &ScanFile) -> (PathBuf, ImportResult) {
    let target = dir.join(format!("scan-{}.sqlite", scanned_at.replace(':', "")));
    let result = import_lines_file(&write_lines(dir, scanned_at, scan), &target, |_| {}).unwrap();
    (target, result)
}

fn exists(p: &Path) -> bool {
    p.exists()
}

#[test]
fn snapshot_ids_are_file_name_safe_and_unique() {
    assert_eq!(snapshot_id("2026-11-12T18:00:00Z", &HashSet::new()), "2026-11-12T18-00-00Z");
    assert_eq!(snapshot_id("2026-11-12T18:00:00.123Z", &HashSet::new()), "2026-11-12T18-00-00Z");
    let taken: HashSet<String> = ["2026-11-12T18-00-00Z".to_string()].into();
    assert_eq!(snapshot_id("2026-11-12T18:00:00Z", &taken), "2026-11-12T18-00-00Z-2");
    assert!(snapshot_id("../bad", &HashSet::new()).starts_with("scan-"));
}

#[test]
fn imports_the_readers_lines_file_into_a_scan_database_reporting_progress() {
    let dir = TempDir::new().unwrap();
    let sample = sample();
    let target = dir.path().join("scan.sqlite");
    let mut progress = Vec::new();
    let source = write_lines(dir.path(), "2026-11-12T18:00:00Z", &sample);
    let result = import_lines_file(&source, &target, |p| progress.push(p)).unwrap();
    assert_eq!(result.counts, ScanDbCounts { players: sample.players.len() as u64, staff: sample.staff.len() as u64 });
    assert_eq!(result.meta.my_club, sample.meta.my_club);
    assert!(result.bytes > 0);
    assert_eq!(scan_meta(&target).unwrap().scanned_at, "2026-11-12T18:00:00Z");
    assert!(!exists(&dir.path().join("scan.sqlite.tmp")));
    assert!(progress.iter().all(|p| (0.0..=1.0).contains(p)));
}

#[test]
fn reports_progress_on_a_big_lines_file() {
    let dir = TempDir::new().unwrap();
    let mut scan = sample();
    let base = scan.players.clone();
    scan.players = (0..12_000).map(|i| ScanPlayer { uid: 10_000_000 + i, ..base[i as usize % base.len()].clone() }).collect();
    let source = write_lines(dir.path(), "2026-11-12T18:00:00Z", &scan);
    let mut progress = Vec::new();
    let result = import_lines_file(&source, &dir.path().join("big.sqlite"), |p| progress.push(p)).unwrap();
    assert_eq!(result.counts.players, 12_000);
    assert_eq!(progress.len(), 2);
    assert!(progress[0] > 0.0 && progress[0] < progress[1] && progress[1] < 1.0);
}

#[test]
fn a_failed_import_leaves_no_database_behind() {
    let dir = TempDir::new().unwrap();
    let source = dir.path().join("broken.ndjson");
    let lines: Vec<String> = scan_to_lines(&sample()).take(3).collect();
    fs::write(&source, lines.join("\n") + "\n{not json\n").unwrap();
    let target = dir.path().join("scan.sqlite");
    let err = import_lines_file(&source, &target, |_| {}).unwrap_err();
    assert!(err.to_string().contains("not valid JSON"));
    assert!(!exists(&target));
    assert!(!exists(&dir.path().join("scan.sqlite.tmp")));
}

#[test]
fn imports_the_bundled_sample_scan_and_loads_it_whole() {
    let dir = TempDir::new().unwrap();
    let sample = sample();
    let target = dir.path().join("sample.sqlite");
    let result = import_json_file(&sample_file(), &target).unwrap();
    assert_eq!(result.counts.players, sample.players.len() as u64);
    let loaded = load_scan_file(&target, &DEFAULT_LOAD_SCOPE).unwrap();
    assert_eq!(loaded.players.len(), sample.players.len());
    assert_eq!(loaded.staff.len(), sample.staff.len());
    assert_eq!(loaded.total_players, sample.players.len() as u64);
    let err = load_scan_file(&dir.path().join("gone.sqlite"), &DEFAULT_LOAD_SCOPE).unwrap_err();
    assert!(err.to_string().contains("missing"));
}

#[test]
fn creates_and_finishes_the_database_the_reader_fills() {
    let dir = TempDir::new().unwrap();
    let sample = sample();
    let filling = dir.path().join("scan.sqlite.filling");
    fs::write(&filling, "left over").unwrap();
    create_reader_db(&filling).unwrap();
    {
        // What the reader does: fill the tables the app made.
        let db = rusqlite::Connection::open(&filling).unwrap();
        let tables: Vec<String> = db
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(tables, ["club", "meta", "nation", "player", "staff"]);
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, 2);
        fill_like_the_reader(&db, &sample);
    }
    let target = dir.path().join("scan.sqlite");
    let result = finish_reader_db(&filling, &target).unwrap();
    assert!(!exists(&filling));
    assert_eq!(result.counts.players, sample.players.len() as u64);
    assert_eq!(result.bytes, fs::metadata(&target).unwrap().len());
    let db = rusqlite::Connection::open(&target).unwrap();
    let indexes: Vec<String> = db
        .prepare("SELECT name FROM sqlite_master WHERE type = 'index' AND sql IS NOT NULL ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(indexes, ["player_age_pa", "player_ca", "player_club", "staff_ca", "staff_club"]);
    let stats: i64 = db.query_row("SELECT count(*) FROM sqlite_stat1", [], |r| r.get(0)).unwrap();
    assert!(stats > 0);
    let stat_tables: i64 =
        db.query_row("SELECT count(*) FROM sqlite_master WHERE name LIKE 'sqlite_stat%'", [], |r| r.get(0)).unwrap();
    assert_eq!(stat_tables, 1, "only sqlite_stat1, like the TypeScript app wrote");
    drop(db);
    assert_eq!(load_scan_file(&target, &DEFAULT_LOAD_SCOPE).unwrap().players.len(), sample.players.len());

    // Not a scan: deleted, with the reason.
    let bogus = dir.path().join("bogus.filling");
    create_reader_db(&bogus).unwrap();
    let err = finish_reader_db(&bogus, &dir.path().join("bogus.sqlite")).unwrap_err();
    assert!(err.to_string().contains("Not a Scout Reporter scan database"));
    assert!(!exists(&bogus));
}

/// Fills the tables [`create_reader_db`] made, as the reader does (it does not create them): the
/// rows are built in a scratch database with the app's writer, then copied over.
fn fill_like_the_reader(db: &rusqlite::Connection, scan: &ScanFile) {
    let scratch = TempDir::new().unwrap();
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

#[test]
fn compares_two_stored_scans_either_way_round() {
    let dir = TempDir::new().unwrap();
    let sample = sample();
    let mut later = sample.clone();
    later.players[0].ca += 9;
    let (a, _) = imported_scan(dir.path(), "2026-11-10T10:00:00Z", &sample);
    let (b, _) = imported_scan(dir.path(), "2026-11-12T10:00:00Z", &later);
    let mut cache = GrowthCache::new();
    let q = GrowthQuery { sort: GrowthSort::CaChange, dir: SortDir::Desc, limit: 3, ..Default::default() };
    for (file, other) in [(&b, &a), (&a, &b)] {
        let page = cache.compare(file, other, &q).unwrap();
        assert_eq!(page.total, sample.players.len() as u64);
        assert_eq!(page.rows[0].player.uid, sample.players[0].uid);
        assert_eq!(page.rows[0].ca_change, 9);
    }
    // The prepared pair does not keep the files open: they can be deleted.
    fs::remove_file(&a).unwrap();
    assert!(cache.compare(&a, &b, &q).unwrap_err().to_string().contains("missing"));
}

fn store_in(dir: &TempDir) -> SnapshotStore {
    SnapshotStore::new(dir.path().join("scans"))
}

fn add(store: &SnapshotStore, work: &Path, at: &str, retention: u32) -> AddedSnapshot {
    let (target, scan) = imported_scan(work, at, &sample());
    store.add(&target, &scan, retention, &AddOptions::default()).unwrap()
}

fn ids(list: &[scoutreporter_core::desktop::bridge::SnapshotInfo]) -> Vec<String> {
    list.iter().map(|s| s.id.clone()).collect()
}

#[test]
fn stores_scans_newest_first_and_prunes_past_the_retention() {
    let work = TempDir::new().unwrap();
    let store = store_in(&work);
    let sample = sample();
    let a = add(&store, work.path(), "2026-11-10T10:00:00Z", 2);
    let b = add(&store, work.path(), "2026-11-11T10:00:00Z", 2);
    assert!(a.deleted.is_empty() && b.deleted.is_empty());
    let c = add(&store, work.path(), "2026-11-12T10:00:00Z", 2);
    assert_eq!(c.deleted, vec![a.snapshot.id.clone()]);
    assert!(!exists(&store.dir(&a.snapshot.id).unwrap()));
    let list = store.list();
    assert_eq!(ids(&list), [c.snapshot.id.clone(), b.snapshot.id.clone()]);
    assert_eq!(list[0].players, sample.players.len() as u64);
    assert_eq!(list[0].my_club, sample.meta.my_club);
    assert!(list[0].bytes.unwrap_or(0) > 0);
    assert_eq!(store.scan_file(&b.snapshot.id).unwrap(), store.dir(&b.snapshot.id).unwrap().join(SCAN_FILE));
    assert_eq!(scan_meta(&store.scan_file(&b.snapshot.id).unwrap()).unwrap().scanned_at, "2026-11-11T10:00:00Z");

    store.delete(&b.snapshot.id).unwrap();
    assert_eq!(ids(&store.list()), [c.snapshot.id.as_str()]);
}

#[test]
fn starred_scans_are_never_pruned_and_do_not_count_towards_the_retention() {
    let work = TempDir::new().unwrap();
    let store = store_in(&work);
    let fav = |on: bool| SnapshotPatch { name: None, favorite: Some(on) };
    let a = add(&store, work.path(), "2026-11-10T10:00:00Z", 2);
    store.update(&a.snapshot.id, &fav(true)).unwrap();
    let b = add(&store, work.path(), "2026-11-11T10:00:00Z", 2);
    let c = add(&store, work.path(), "2026-11-12T10:00:00Z", 2);
    // Two unstarred (b, c) plus the starred one: nothing deleted yet.
    assert!(c.deleted.is_empty());
    let d = add(&store, work.path(), "2026-11-13T10:00:00Z", 2);
    // The oldest unstarred one goes, not the older starred one.
    assert_eq!(d.deleted, vec![b.snapshot.id.clone()]);
    let list = store.list();
    assert_eq!(ids(&list), [d.snapshot.id.clone(), c.snapshot.id.clone(), a.snapshot.id.clone()]);
    assert!(list[2].favorite);
    assert!(exists(&store.dir(&a.snapshot.id).unwrap()));

    // Unstarred, it is pruned like any other on the next scan.
    store.update(&a.snapshot.id, &fav(false)).unwrap();
    let index: serde_json::Value = serde_json::from_str(&fs::read_to_string(store.root.join("index.json")).unwrap()).unwrap();
    assert!(index[2].get("favorite").is_none());
    let e = add(&store, work.path(), "2026-11-14T10:00:00Z", 2);
    let mut deleted = e.deleted.clone();
    deleted.sort();
    let mut want = vec![a.snapshot.id.clone(), c.snapshot.id.clone()];
    want.sort();
    assert_eq!(deleted, want);

    // Deleting a starred scan yourself still works.
    store.update(&e.snapshot.id, &fav(true)).unwrap();
    store.delete(&e.snapshot.id).unwrap();
    assert_eq!(ids(&store.list()), [d.snapshot.id.as_str()]);
}

#[test]
fn renames_a_stored_scan_an_empty_name_brings_back_the_date() {
    let work = TempDir::new().unwrap();
    let store = store_in(&work);
    let snapshot = add(&store, work.path(), "2026-11-10T10:00:00Z", 5).snapshot;
    let name = |n: Option<&str>| SnapshotPatch { name: Some(n.map(str::to_string)), favorite: None };

    let named = store.update(&snapshot.id, &name(Some("  Before the   January window  "))).unwrap();
    assert_eq!(named.name.as_deref(), Some("Before the January window"));
    assert_eq!(store.list()[0].name.as_deref(), Some("Before the January window"));
    assert_eq!(store.update(&snapshot.id, &name(Some(&"x".repeat(200)))).unwrap().name.unwrap().len(), SNAPSHOT_NAME_MAX);
    assert_eq!(store.update(&snapshot.id, &name(Some("   "))).unwrap().name, None);
    assert_eq!(store.update(&snapshot.id, &name(None)).unwrap().name, None);
    let gone = store.update("2020-01-01T00-00-00Z", &name(Some("gone"))).unwrap_err();
    assert!(gone.to_string().contains("no longer stored"));
}

#[test]
fn a_stored_scan_says_when_it_kept_only_the_search() {
    let work = TempDir::new().unwrap();
    let store = store_in(&work);
    let sample = sample();
    let my_club = sample.meta.my_club.clone();
    let mut searched = sample.clone();
    searched.meta.scope = Some(ScanScope::Search);
    searched.meta.search_players = Some(1);
    searched.players = sample
        .players
        .iter()
        .enumerate()
        .filter(|(i, p)| p.club == my_club || *i == 0)
        .enumerate()
        .map(|(i, (_, p))| ScanPlayer { in_search: i == 0 || p.in_search, ..p.clone() })
        .collect();
    searched.staff = sample.staff.iter().filter(|s| s.club == my_club).cloned().collect::<Vec<ScanStaff>>();
    let (a_file, a) = imported_scan(work.path(), "2026-11-10T10:00:00Z", &searched);
    let (b_file, b) = imported_scan(work.path(), "2026-11-11T10:00:00Z", &sample);
    let search = store.add(&a_file, &a, 5, &AddOptions::default()).unwrap().snapshot;
    let whole = store.add(&b_file, &b, 5, &AddOptions::default()).unwrap().snapshot;
    assert_eq!(search.scope, Some(ScanScope::Search));
    assert_eq!(search.search_players, Some(1));
    assert_eq!(search.players, searched.players.len() as u64);
    assert_eq!(whole.scope, None);

    // The screens get all of it.
    let loaded = load_scan_file(&store.scan_file(&search.id).unwrap(), &DEFAULT_LOAD_SCOPE).unwrap();
    assert_eq!(loaded.scope, ScanScope::Search);
    assert_eq!(loaded.players.len(), searched.players.len());
    assert_eq!(loaded.staff.len(), searched.staff.len());
}

#[test]
fn marks_the_sample_scan_and_keeps_diagnostics() {
    let dir = TempDir::new().unwrap();
    let store = SnapshotStore::new(dir.path().join("scans"));
    let target = dir.path().join("sample.sqlite");
    let imported = import_json_file(&sample_file(), &target).unwrap();
    let diagnostics = dir.path().join("diag.txt");
    fs::write(&diagnostics, "hello").unwrap();
    let opts = AddOptions { sample: true, diagnostics: Some(diagnostics) };
    let snapshot = store.add(&target, &imported, 5, &opts).unwrap().snapshot;
    assert!(snapshot.sample);
    assert!(exists(&sample_file()));
    assert_eq!(fs::read_to_string(store.dir(&snapshot.id).unwrap().join("diagnostics.txt")).unwrap(), "hello");
}

#[test]
fn rejects_ids_that_could_leave_the_store() {
    let dir = TempDir::new().unwrap();
    let store = SnapshotStore::new(dir.path());
    assert!(store.dir("../../etc").unwrap_err().to_string().contains("Invalid snapshot id"));
    assert!(store.dir("a/b").is_err());
    assert!(store.dir("a\\b").is_err());
}

#[test]
fn reads_an_index_json_written_by_the_typescript_app() {
    let dir = TempDir::new().unwrap();
    let store = SnapshotStore::new(dir.path());
    let id = "2026-11-12T18-00-00Z";
    fs::create_dir_all(dir.path().join(id)).unwrap();
    fs::write(dir.path().join(id).join(SCAN_FILE), "x").unwrap();
    let entry = json!({
        "id": id, "scannedAt": "2026-11-12T18:00:00Z", "gameDate": "2027-08-14", "game": "FM27", "gameVersion": "27.0.1.0",
        "versionOk": true, "manager": "M", "myClub": "C", "players": 66, "staff": 120, "database": "men", "bytes": 1234,
        "searchPlayers": 3, "scope": "search", "name": "Mine", "favorite": true
    });
    let index = json!([entry.clone(), { "id": "../evil", "scannedAt": "x" }, null, 5]);
    fs::write(dir.path().join("index.json"), serde_json::to_string_pretty(&index).unwrap()).unwrap();
    let list = store.list();
    assert_eq!(list.len(), 1);
    assert_eq!(serde_json::to_value(&list[0]).unwrap(), entry);
    // Written back as the TypeScript app wrote it (1-space indentation).
    store.update(id, &SnapshotPatch::default()).unwrap();
    let text = fs::read_to_string(dir.path().join("index.json")).unwrap();
    assert!(text.starts_with("[\n {\n  \"id\": "), "{text}");
    // A missing or broken index is empty.
    fs::write(dir.path().join("index.json"), "{oops").unwrap();
    assert!(store.list().is_empty());
}

#[test]
fn settings_file() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("sub").join("settings.json");
    assert_eq!(load_settings(&file), DEFAULT_DESKTOP_SETTINGS);
    let saved = save_settings(&file, &DEFAULT_DESKTOP_SETTINGS, &json!({ "retention": 3, "language": "fr", "bogus": 1 })).unwrap();
    assert_eq!(saved.retention, 3);
    assert_eq!(saved.language.as_deref(), Some("fr"));
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("{\n  \"retention\": 3,\n  \"hotkey\": true,"), "{text}");
    assert!(!text.contains("bogus"));
    assert_eq!(load_settings(&file), saved);
    // An older file: unknown fields dropped, bad values replaced.
    fs::write(&file, r#"{"hideHidden":true,"retention":3,"scanMode":"full","load":{"minCa":70},"database":"martians"}"#).unwrap();
    let old = load_settings(&file);
    assert!(old.hide_hidden);
    assert_eq!(old.retention, 3);
    assert_eq!(old.database, scoutreporter_core::scan::schema::ScanDatabase::Men);
    fs::write(&file, "not json").unwrap();
    assert_eq!(load_settings(&file), DEFAULT_DESKTOP_SETTINGS);
}

#[test]
fn a_file_loads_the_same_as_an_in_memory_database() {
    // On a file the queries run on several connections at once; the result must not change.
    use scoutreporter_core::desktop::bridge::LoadScope;
    let dir = TempDir::new().unwrap();
    let mut scan = sample();
    let mut n = 0;
    for p in &mut scan.players {
        if p.club != scan.meta.my_club {
            p.in_search = n % 2 == 0;
            n += 1;
        }
    }
    let file = dir.path().join("scan.sqlite");
    write_scan_file(&create_scan_db(&file).unwrap(), &scan).unwrap();
    let memory = rusqlite::Connection::open_in_memory().unwrap();
    write_scan_file(&memory, &scan).unwrap();
    let tight = LoadScope { min_ca: 140, young_max_age: 19, young_min_pa: 150, max_players: 20, staff_min_ca: 120, max_staff: 7, ..DEFAULT_LOAD_SCOPE };
    for scope in [DEFAULT_LOAD_SCOPE, tight, LoadScope { only_search: true, ..tight }, LoadScope { only_club: true, ..tight }] {
        let from_file = load_scan_file(&file, &scope).unwrap();
        let from_memory = load_scan(&memory, &scope).unwrap();
        assert_eq!(from_file, from_memory, "{scope:?}");
        assert!(from_file.search_players > 0);
    }
}
