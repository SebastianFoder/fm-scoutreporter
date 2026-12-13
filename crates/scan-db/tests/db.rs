//! Port of packages/core/scan/db/db.test.ts.

use rusqlite::Connection;
use scoutreporter_core::desktop::bridge::{BySearch, DEFAULT_LOAD_SCOPE, GrowthQuery, LoadScope};
use scoutreporter_core::scan::growth::{GrowthFilter, GrowthSort, PlayerGrowth, SortDir, compare_scans, filter_growth, sort_growth};
use scoutreporter_core::scan::schema::{
    SCAN_SCHEMA_VERSION, ScanFile, ScanHidden, ScanPlayer, ScanPositions, ScanScope, ScanStaff, ScanTransferStatus, parse_scan_file,
};
use scoutreporter_core::AttributeKey;
use scoutreporter_scan_db::*;
use std::collections::HashMap;
use std::io::Cursor;
use std::path::PathBuf;
use tempfile::TempDir;

const SAMPLE_JSON: &str = include_str!("../../../packages/core/fixtures/scan-sample.json");

fn sample() -> ScanFile {
    parse_scan_file(SAMPLE_JSON).unwrap()
}

fn by_uid<T: Clone>(list: &[T], uid: impl Fn(&T) -> i64) -> Vec<T> {
    let mut v = list.to_vec();
    v.sort_by_key(|x| uid(x));
    v
}
fn players_by_uid(list: &[ScanPlayer]) -> Vec<ScanPlayer> {
    by_uid(list, |p| p.uid)
}
fn staff_by_uid(list: &[ScanStaff]) -> Vec<ScanStaff> {
    by_uid(list, |s| s.uid)
}
fn uids_of(list: &[ScanPlayer]) -> Vec<i64> {
    let mut v: Vec<i64> = list.iter().map(|p| p.uid).collect();
    v.sort();
    v
}

fn memory_db(scan: &ScanFile) -> Connection {
    let db = Connection::open_in_memory().unwrap();
    write_scan_file(&db, scan).unwrap();
    db
}

fn file_db(dir: &TempDir, name: &str, scan: &ScanFile) -> PathBuf {
    let file = dir.path().join(name);
    let db = create_scan_db(&file).unwrap();
    write_scan_file(&db, scan).unwrap();
    file
}

fn lines_of(scan: &ScanFile) -> Vec<String> {
    scan_to_lines(scan).collect()
}

fn import(db: &Connection, lines: &[String]) -> Result<(scoutreporter_core::scan::schema::ScanMeta, ScanDbCounts)> {
    import_scan_lines(db, Cursor::new(lines.join("\n")), |_| {})
}

#[test]
fn the_sample_fixture_uses_the_current_scan_format_version() {
    assert_eq!(sample().schema_version, SCAN_SCHEMA_VERSION);
}

#[test]
fn a_scan_survives_the_database_unchanged() {
    let sample = sample();
    let db = memory_db(&sample);
    assert_scan_db(&db).unwrap();
    assert_eq!(read_scan_meta(&db).unwrap(), sample.meta);
    assert_eq!(scan_db_counts(&db).unwrap(), ScanDbCounts { players: sample.players.len() as u64, staff: sample.staff.len() as u64 });
    assert_eq!(all_players(&db).unwrap(), players_by_uid(&sample.players));
    assert_eq!(all_staff(&db).unwrap(), staff_by_uid(&sample.staff));
}

#[test]
fn keeps_optional_fields_loans_female_players_unknown_values_missing_positions() {
    let sample = sample();
    let p = &sample.players[0];
    let mut odd = ScanPlayer {
        uid: 1,
        owner_club: Some("Parent FC".into()),
        female: true,
        team_type: Some(12),
        wage: None,
        value: None,
        height: None,
        birth_date: None,
        age: None,
        club: None,
        division: None,
        positions: ScanPositions::from_pairs([("GK", 20), ("SW", 1)]),
        transfer_status: ScanTransferStatus { listed: true, loan_listed: false, not_for_sale: true, set_for_release: false },
        hidden: ScanHidden::default(),
        ..p.clone()
    };
    odd.personality.controversy = None;
    // A missing attribute stays missing, a 0 stays 0.
    odd.attributes.set(AttributeKey::Pace, None);
    odd.attributes.set(AttributeKey::Flair, Some(0));
    let db = memory_db(&ScanFile { players: vec![odd.clone()], staff: vec![], ..sample.clone() });
    assert_eq!(all_players(&db).unwrap(), vec![odd]);
}

#[test]
fn imports_the_readers_lines_file_the_same_as_an_in_memory_scan() {
    let sample = sample();
    let db = Connection::open_in_memory().unwrap();
    let mut batches = 0;
    let (meta, counts) = import_scan_lines(&db, Cursor::new(lines_of(&sample).join("\n")), |_| batches += 1).unwrap();
    assert_eq!(meta, sample.meta);
    assert_eq!(counts, ScanDbCounts { players: sample.players.len() as u64, staff: sample.staff.len() as u64 });
    assert_eq!(all_players(&db).unwrap(), players_by_uid(&sample.players));
    assert_eq!(all_staff(&db).unwrap(), staff_by_uid(&sample.staff));
}

#[test]
fn rejects_files_that_are_not_scans_and_leaves_nothing_half_written() {
    let sample = sample();
    let lines = lines_of(&sample);
    let fresh = || Connection::open_in_memory().unwrap();
    let err = |r: Result<(scoutreporter_core::scan::schema::ScanMeta, ScanDbCounts)>| r.expect_err("should fail").to_string();
    assert!(err(import(&fresh(), &[r#"{"schema":"other"}"#.into()])).contains("Not a Scout Reporter scan"));
    let v99 = lines[0].replace(&format!("\"schemaVersion\":{SCAN_SCHEMA_VERSION}"), "\"schemaVersion\":99");
    assert!(err(import(&fresh(), &[v99])).contains("not supported"));
    assert!(err(import(&fresh(), &[])).contains("empty"));
    let db = fresh();
    let e = err(import(&db, &[lines[0].clone(), lines[1].clone(), "{oops".into()]));
    assert!(e.starts_with("Line 3 ") && e.contains("not valid JSON"), "{e}");
    assert_eq!(scan_db_counts(&db).unwrap().players, 0);
    assert!(assert_scan_db(&fresh()).unwrap_err().to_string().contains("Not a Scout Reporter scan database"));
}

#[test]
fn a_scan_that_fits_under_the_limits_loads_whole() {
    let sample = sample();
    let loaded = load_scan(&memory_db(&sample), &DEFAULT_LOAD_SCOPE).unwrap();
    assert_eq!(loaded.players.len(), sample.players.len());
    assert_eq!(loaded.staff.len(), sample.staff.len());
    assert_eq!(loaded.total_players, sample.players.len() as u64);
    assert_eq!(loaded.meta, sample.meta);
}

#[test]
fn a_big_scan_loads_your_club_plus_the_players_and_staff_worth_scouting() {
    let sample = sample();
    let my_club = sample.meta.my_club.clone().unwrap();
    let mine = |c: &Option<String>| c.as_deref() == Some(my_club.as_str());
    let scope = LoadScope {
        min_ca: 140,
        young_max_age: 19,
        young_min_pa: 150,
        max_players: 60,
        staff_min_ca: 120,
        max_staff: 50,
        only_club: false,
        only_search: false,
    };
    let loaded = load_scan(&memory_db(&sample), &scope).unwrap();

    let expected: Vec<ScanPlayer> = sample
        .players
        .iter()
        .filter(|p| {
            mine(&p.club)
                || p.ca as i32 >= scope.min_ca
                || (p.age.map_or(99, i32::from) <= scope.young_max_age && p.pa as i32 >= scope.young_min_pa)
        })
        .cloned()
        .collect();
    assert!(expected.len() < sample.players.len(), "the scope should leave some players out");
    assert!(expected.len() <= scope.max_players as usize);
    assert_eq!(players_by_uid(&loaded.players), players_by_uid(&expected));
    // Your club first, then best CA first.
    let first_other = loaded.players.iter().position(|p| !mine(&p.club)).unwrap();
    assert!(loaded.players[..first_other].iter().all(|p| mine(&p.club)));
    let others: Vec<i16> = loaded.players[first_other..].iter().map(|p| p.ca).collect();
    let mut sorted = others.clone();
    sorted.sort_by(|a, b| b.cmp(a));
    assert_eq!(others, sorted);
    assert_eq!(loaded.total_players, sample.players.len() as u64);

    let staff: Vec<ScanStaff> =
        sample.staff.iter().filter(|s| mine(&s.club) || s.ca as i32 >= scope.staff_min_ca).cloned().collect();
    let want = if staff.len() > scope.max_staff as usize { loaded.staff.clone() } else { staff };
    assert_eq!(staff_by_uid(&loaded.staff), staff_by_uid(&want));
    assert!(loaded.staff.len() <= scope.max_staff as usize);

    // The cap wins: your club is kept first.
    let capped = load_scan(&memory_db(&sample), &LoadScope { max_players: 10, ..scope }).unwrap();
    assert_eq!(capped.players.len(), 10);
    assert!(capped.players.iter().all(|p| mine(&p.club)));
}

/// The sample with FM search results: every second player and staff member who is not at your club.
fn searched_scan() -> ScanFile {
    let mut scan = sample();
    let my_club = scan.meta.my_club.clone();
    let mut others = 0;
    for p in &mut scan.players {
        if p.club != my_club {
            if others % 2 == 0 {
                p.in_search = true;
            }
            others += 1;
        }
    }
    others = 0;
    for s in &mut scan.staff {
        if s.club != my_club {
            if others % 2 == 0 {
                s.in_search = true;
            }
            others += 1;
        }
    }
    scan.meta.search_players = Some(scan.players.iter().filter(|p| p.in_search).count() as u32);
    scan.meta.search_staff = Some(scan.staff.iter().filter(|s| s.in_search).count() as u32);
    scan
}

#[test]
fn keeps_fms_search_result_and_club_reputations() {
    let mut scan = searched_scan();
    for p in &mut scan.players {
        if let Some(c) = &p.club {
            p.club_reputation = Some(4000 + c.len() as i32);
        }
    }
    let db = memory_db(&scan);
    assert_eq!(all_players(&db).unwrap(), players_by_uid(&scan.players));
    assert_eq!(all_staff(&db).unwrap(), staff_by_uid(&scan.staff));
    assert!(scan.meta.search_players.unwrap() > 0 && scan.meta.search_staff.unwrap() > 0);
}

#[test]
fn can_load_only_the_people_from_fms_search_plus_your_club() {
    let scan = searched_scan();
    let my_club = scan.meta.my_club.clone();
    let db = memory_db(&scan);
    let off = load_scan(&db, &DEFAULT_LOAD_SCOPE).unwrap();
    assert_eq!(off.players.len(), scan.players.len());
    assert_eq!(off.by_search, BySearch { players: false, staff: false });
    assert_eq!(off.scope, ScanScope::Full);
    assert_eq!(Some(off.search_players as u32), scan.meta.search_players);

    let on = load_scan(&db, &LoadScope { only_search: true, ..DEFAULT_LOAD_SCOPE }).unwrap();
    assert_eq!(on.by_search, BySearch { players: true, staff: true });
    let want: Vec<ScanPlayer> = scan.players.iter().filter(|p| p.in_search || p.club == my_club).cloned().collect();
    assert_eq!(players_by_uid(&on.players), players_by_uid(&want));
    let want: Vec<ScanStaff> = scan.staff.iter().filter(|s| s.in_search || s.club == my_club).cloned().collect();
    assert_eq!(staff_by_uid(&on.staff), staff_by_uid(&want));
    assert!(on.players.iter().any(|p| p.in_search) && on.players.iter().any(|p| p.club == my_club && !p.in_search));

    // A search result over the limit is cut down like a big scan: the CA and PA limits apply inside it.
    let scope = LoadScope { only_search: true, max_players: 5, min_ca: 150, young_max_age: 0, young_min_pa: 200, ..DEFAULT_LOAD_SCOPE };
    let cut = load_scan(&db, &scope).unwrap();
    assert!(cut.players.len() <= 5);
    assert!(cut.players.iter().all(|p| p.club == my_club || (p.in_search && p.ca >= 150)));
}

#[test]
fn a_scan_that_kept_only_the_search_loads_whole_loaned_out_players_included() {
    let full = searched_scan();
    let my_club = full.meta.my_club.clone();
    // What the reader keeps with --only-search: the search, your club, and your players out on loan.
    let loanee = full.players.iter().find(|p| p.club != my_club && !p.in_search).unwrap().uid;
    let players: Vec<ScanPlayer> = full
        .players
        .iter()
        .map(|p| if p.uid == loanee { ScanPlayer { owner_club: my_club.clone(), ..p.clone() } } else { p.clone() })
        .filter(|p| p.in_search || p.club == my_club || p.uid == loanee)
        .collect();
    let staff: Vec<ScanStaff> = full.staff.iter().filter(|s| s.club == my_club).cloned().collect();
    let mut scan = ScanFile { players: players.clone(), staff: staff.clone(), ..full.clone() };
    scan.meta.scope = Some(ScanScope::Search);
    scan.meta.search_staff = Some(0);
    assert!(players.len() < full.players.len());

    for only_search in [true, false] {
        let loaded = load_scan(&memory_db(&scan), &LoadScope { only_search, ..DEFAULT_LOAD_SCOPE }).unwrap();
        assert_eq!(loaded.scope, ScanScope::Search);
        assert_eq!(players_by_uid(&loaded.players), players_by_uid(&players));
        assert_eq!(staff_by_uid(&loaded.staff), staff_by_uid(&staff));
        assert_eq!(loaded.by_search, BySearch { players: true, staff: false });
        assert_eq!(Some(loaded.search_players as u32), scan.meta.search_players);
    }

    // Over the limit it is cut like any big scan: your club first, then the best by the CA and PA limits.
    let scope = LoadScope { only_search: true, max_players: 5, min_ca: 150, young_max_age: 0, young_min_pa: 200, ..DEFAULT_LOAD_SCOPE };
    let cut = load_scan(&memory_db(&scan), &scope).unwrap();
    assert!(cut.players.len() <= 5);
    assert!(cut.players.iter().all(|p| p.club == my_club || p.ca >= 150));
}

#[test]
fn a_scan_without_an_fm_search_loads_as_usual_when_only_the_search_is_wanted() {
    let sample = sample();
    let loaded = load_scan(&memory_db(&sample), &LoadScope { only_search: true, ..DEFAULT_LOAD_SCOPE }).unwrap();
    assert_eq!(loaded.players.len(), sample.players.len());
    assert_eq!(loaded.staff.len(), sample.staff.len());
    assert_eq!(loaded.by_search, BySearch::default());
    assert_eq!(loaded.search_players, 0);
}

#[test]
fn club_only_loads_both_sides_of_loans_and_club_staff_from_stored_scans() {
    let sample = sample();
    let my_club = sample.meta.my_club.clone();
    let s = |v: &str| Some(v.to_string());
    let players = vec![
        ScanPlayer { club: my_club.clone(), owner_club: None, ..sample.players[0].clone() },
        ScanPlayer { club: my_club.clone(), owner_club: s("Parent FC"), ..sample.players[1].clone() },
        ScanPlayer { club: s("Loan FC"), owner_club: my_club.clone(), ca: 20, pa: 30, in_search: false, ..sample.players[2].clone() },
        ScanPlayer { club: s("Other FC"), owner_club: s("Parent FC"), in_search: true, ..sample.players[3].clone() },
    ];
    let staff = vec![
        ScanStaff { club: my_club.clone(), ..sample.staff[0].clone() },
        ScanStaff { club: s("Other FC"), in_search: true, ..sample.staff[1].clone() },
    ];
    let load_scope = LoadScope { only_club: true, only_search: true, max_players: 1, ..DEFAULT_LOAD_SCOPE };
    for scope in [ScanScope::Full, ScanScope::Search, ScanScope::Club] {
        let mut scan = ScanFile { players: players.clone(), staff: staff.clone(), ..sample.clone() };
        scan.meta.scope = Some(scope);
        let db = memory_db(&scan);
        let loaded = load_scan(&db, &load_scope).unwrap();
        assert_eq!(loaded.scope, scope);
        assert_eq!(loaded.total_players, 4);
        assert_eq!(loaded.total_staff, 2);
        assert_eq!(uids_of(&loaded.players), uids_of(&players[..3]));
        assert_eq!(loaded.staff.iter().map(|s| s.uid).collect::<Vec<_>>(), vec![staff[0].uid]);
        assert_eq!(loaded.by_search, BySearch::default());
        assert_eq!(load_scan(&db, &DEFAULT_LOAD_SCOPE).unwrap().players.len(), if scope == ScanScope::Club { 3 } else { 4 });
    }
}

#[test]
fn club_only_reports_when_the_scan_has_no_managed_club() {
    let mut scan = sample();
    scan.meta.my_club = None;
    let db = memory_db(&scan);
    let err = load_scan(&db, &LoadScope { only_club: true, ..DEFAULT_LOAD_SCOPE }).unwrap_err();
    assert!(err.to_string().contains("no managed club"));
}

fn later_scan() -> ScanFile {
    let sample = sample();
    let mut players: Vec<ScanPlayer> = sample
        .players
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if i % 3 != 0 {
                return p.clone();
            }
            let step = (i % 7) as i16 - 2;
            let mut q = p.clone();
            q.ca = p.ca + step * 3;
            q.pa = p.pa + (i % 2) as i16;
            q.age = Some(p.age.unwrap_or(20) + 1);
            let pace = p.attributes.value(AttributeKey::Pace) as i16 + step;
            q.attributes.set(AttributeKey::Pace, Some(pace as u8));
            q.attributes.set(AttributeKey::Finishing, Some(p.attributes.value(AttributeKey::Finishing) - 1));
            q
        })
        .collect();
    players.remove(5); // left the database
    players.push(ScanPlayer { uid: 999_999_999, name: "Newgen".into(), ..sample.players[1].clone() });
    let mut later = ScanFile { players, ..sample };
    later.meta.game_date = Some("2028-08-14".into());
    later.meta.scanned_at = "2026-12-01T10:00:00Z".into();
    later
}

fn query(sort: GrowthSort, dir: SortDir) -> GrowthQuery {
    GrowthQuery { sort, dir, limit: 1000, ..Default::default() }
}

#[test]
fn growth_in_sql_matches_the_in_memory_comparison() {
    let dir = TempDir::new().unwrap();
    let sample = sample();
    let later = later_scan();
    let older_file = file_db(&dir, "older.sqlite", &sample);
    let later_file = file_db(&dir, "later.sqlite", &later);
    let scratch = Connection::open_in_memory().unwrap();
    let prepared = prepare_growth(&scratch, &later_file, &older_file).unwrap();
    assert_eq!(prepared.older, older_file);
    assert_eq!(prepared.newer, later_file);
    let report = compare_scans(&sample, &later);

    let name_part: String = sample.players[3].name.chars().take(4).collect();
    let queries = [
        query(GrowthSort::CaChange, SortDir::Desc),
        query(GrowthSort::AttributeChange, SortDir::Asc),
        GrowthQuery { min_ca_gain: Some(3), ..query(GrowthSort::PaChange, SortDir::Desc) },
        GrowthQuery { max_age: Some(22), ..query(GrowthSort::Ca, SortDir::Desc) },
        GrowthQuery { query: Some(name_part), ..query(GrowthSort::Age, SortDir::Asc) },
    ];
    let sort_value = |s: GrowthSort, r: &PlayerGrowth| -> i32 {
        match s {
            GrowthSort::CaChange => r.ca_change,
            GrowthSort::AttributeChange => r.attribute_change,
            GrowthSort::PaChange => r.pa_change,
            GrowthSort::Ca => r.player.ca as i32,
            _ => r.player.age.map_or(-1, i32::from),
        }
    };
    for q in &queries {
        let filter = GrowthFilter { min_ca_gain: q.min_ca_gain, max_age: q.max_age, query: q.query.clone() };
        let expected = sort_growth(&filter_growth(&report.rows, &filter), q.sort, q.dir);
        let page = query_growth(&scratch, &prepared, q).unwrap();
        assert_eq!(page.total, expected.len() as u64, "{q:?}");
        assert_eq!(page.new_players, 1);
        assert_eq!(page.days, report.days);
        // Same players with the same changes, in the same sort order (ties may differ).
        let want: HashMap<i64, &PlayerGrowth> = expected.iter().map(|r| (r.player.uid, *r)).collect();
        for row in &page.rows {
            assert_eq!(Some(row), want.get(&row.player.uid).copied(), "{q:?} uid {}", row.player.uid);
        }
        assert_eq!(
            page.rows.iter().map(|r| sort_value(q.sort, r)).collect::<Vec<_>>(),
            expected.iter().map(|r| sort_value(q.sort, r)).collect::<Vec<_>>()
        );
    }

    // Paging.
    let all = query_growth(&scratch, &prepared, &query(GrowthSort::CaChange, SortDir::Desc)).unwrap();
    let second =
        query_growth(&scratch, &prepared, &GrowthQuery { limit: 10, offset: Some(10), ..query(GrowthSort::CaChange, SortDir::Desc) })
            .unwrap();
    assert_eq!(
        second.rows.iter().map(|r| r.player.uid).collect::<Vec<_>>(),
        all.rows[10..20].iter().map(|r| r.player.uid).collect::<Vec<_>>()
    );
    assert_eq!(second.total, all.total);
    // The scan files are not held open between queries (Windows could not delete them).
    std::fs::remove_file(&later_file).unwrap();
    assert!(query_growth(&scratch, &prepared, &GrowthQuery { limit: 5, ..query(GrowthSort::CaChange, SortDir::Desc) }).is_err());
    assert!(!later_file.exists());
}

#[test]
fn growth_runs_from_the_earlier_scan_whichever_way_round_the_scans_are_picked() {
    let dir = TempDir::new().unwrap();
    let sample = sample();
    let later = later_scan();
    let older_file = file_db(&dir, "older.sqlite", &sample);
    let later_file = file_db(&dir, "later.sqlite", &later);
    let q = GrowthQuery { limit: 5, ..query(GrowthSort::CaChange, SortDir::Desc) };
    let page = compare_scan_db_files(&Connection::open_in_memory().unwrap(), &older_file, &later_file, &q).unwrap();
    let report = compare_scans(&sample, &later);
    let all: Vec<&PlayerGrowth> = report.rows.iter().collect();
    let expected = sort_growth(&all, GrowthSort::CaChange, SortDir::Desc);
    assert_eq!(page.rows.iter().map(|r| r.ca_change).collect::<Vec<_>>(), expected[..5].iter().map(|r| r.ca_change).collect::<Vec<_>>());
    assert_eq!(page.new_players, 1);
}
