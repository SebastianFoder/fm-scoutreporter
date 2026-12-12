//! The reader's tests that do not need the game (port of reader/tests/ReaderTests.cs). Reading a
//! live FM is checked with `node reader/tools/scan-check.mjs` (see PERFORMANCE.md).

use serde_json::Value;

use crate::date::{Date, DateTime};
use crate::decode;
use crate::diagnostics;
use crate::dump_writer;
use crate::error::ErrorCode;
use crate::fields::{self, Fields};
use crate::json::JsonWriter;
use crate::person::{Person, name};
use crate::scanner::{DatabaseChoice, GameDateSource, ScanResult, ScanScope};

// ---------- decode ----------

#[test]
fn attributes_are_stored_times_five() {
    for (raw, expected) in [(0, 0), (5, 1), (62, 12), (63, 13), (100, 20), (255, 20)] {
        // 62: 12.4 rounds down; 63: 12.6 rounds up; 255: out of range clamps
        assert_eq!(decode::attribute(raw), expected, "raw {raw}");
    }
}

#[test]
fn raw_personality_values_outside_1_to_20_are_unknown() {
    assert_eq!(decode::raw20(0), 0);
    assert_eq!(decode::raw20(15), 15);
    assert_eq!(decode::raw20(21), 0);
}

#[test]
fn fm_dates_decode_to_year_and_day_of_year() {
    let raw = (2027u32 << 16) | 182;
    assert_eq!(decode::fm_date(raw), (2027, 182));
    assert_eq!(decode::fm_date_iso(raw, 1900).as_deref(), Some("2027-07-01"));
    assert_eq!(decode::fm_date(0xFFFF_FFFF), (0, 0));
    assert_eq!(decode::fm_date_iso((1999u32 << 16) | 10, 2000), None);
    // Day 366 in a non-leap year is not a date.
    assert_eq!(decode::fm_date_iso((2027u32 << 16) | 366, 1900), None);
    assert_eq!(decode::fm_date_iso((2028u32 << 16) | 366, 1900).as_deref(), Some("2028-12-31"));
}

#[test]
fn age_counts_birthdays() {
    let today = Date::new(2027, 7, 1); // day 182
    assert_eq!(decode::age_at(2007, 182, today), 20);
    assert_eq!(decode::age_at(2007, 183, today), 19);
    assert_eq!(decode::age_at(0, 0, today), 0);
}

#[test]
fn money_sentinels_mean_unknown() {
    assert_eq!(decode::money(0xFFFF_FFFF), -1);
    assert_eq!(decode::money(2_500_000), 2_500_000);
    assert_eq!(decode::money_value(300_000_000), -1);
}

#[test]
fn only_plausible_names_pass() {
    for (n, expected) in [
        (Some("Feyenoord"), true),
        (Some("Lech Poznań"), true),
        (Some("Fenerbahçe"), true),
        (Some("Д"), false),
        (Some("Динамо Москва"), false),
        (Some("x"), false),
        (None, false),
    ] {
        assert_eq!(decode::plausible_name(n), expected, "{n:?}");
    }
}

#[test]
fn job_preferences_pick_the_top_groups() {
    let mut table = [0u8; 15];
    table[2] = 18;
    table[5] = 18;
    table[0] = 9;
    let (preferred, scores) = decode::job_preferences(Some(&table));
    assert_eq!(preferred, vec![2, 5]);
    assert_eq!(scores, Some(table));

    let mut weak = [0u8; 15];
    weak[3] = 8;
    assert!(decode::job_preferences(Some(&weak)).0.is_empty());
    assert!(decode::job_preferences(Some(&weak)).1.is_some());

    let mut corrupt = [0u8; 15];
    corrupt[1] = 200;
    assert!(decode::job_preferences(Some(&corrupt)).1.is_none());
    assert!(decode::job_preferences(Some(&[0u8; 3])).1.is_none());
}

#[test]
fn job_ids_have_english_names() {
    assert_eq!(decode::job_name(64), Some("Head of Youth Development"));
    assert_eq!(decode::job_name(60), Some("Performance Analyst"));
    assert_eq!(decode::job_name(999), None);
}

// ---------- fields ----------

#[test]
fn versions_resolve_to_their_layout() {
    let (fm27, ok27) = Fields::resolve(27, 0);
    assert_eq!(fm27.game, "FM27");
    assert!(ok27);
    assert_eq!(fm27.human_manager_offset, 0x440);

    let (fm271, ok271) = Fields::resolve(27, 1);
    assert_eq!(fm271.game, "FM27");
    assert!(ok271);
    assert!(std::ptr::eq(fm27, fm271));

    let (fm272, ok272) = Fields::resolve(27, 2);
    assert_eq!(fm272.game, "FM27");
    assert!(ok272);
    assert!(std::ptr::eq(fm27, fm272));

    let (fm26, ok26) = Fields::resolve(26, 3);
    assert_eq!(fm26.game, "FM26");
    assert!(ok26);
    assert_eq!(fm26.human_manager_offset, 0x450);
}

#[test]
fn minors_outside_the_verified_set_keep_their_layout_and_are_flagged() {
    let (fm273, ok273) = Fields::resolve(27, 3);
    assert_eq!(fm273.game, "FM27");
    assert!(!ok273);
    let (fm262, ok262) = Fields::resolve(26, 2);
    assert_eq!(fm262.game, "FM26");
    assert!(!ok262);
}

#[test]
fn supported_version_lists_the_verified_versions() {
    assert_eq!(fields::FM27.supported_version(), "27.0, 27.1, 27.2");
    assert_eq!(fields::FM26.supported_version(), "26.3");
    assert_eq!(crate::supported_versions(), "FM27 27.0, 27.1, 27.2; FM26 26.3");
}

#[test]
fn unknown_versions_use_the_newest_layout_and_are_flagged() {
    for (major, minor) in [(28, 0), (28, 1)] {
        let (layout, ok) = Fields::resolve(major, minor);
        assert!(std::ptr::eq(layout, fields::ALL[0]));
        assert_eq!(layout.game, "FM27");
        assert!(!ok);
    }
}

#[test]
fn attribute_offsets_are_unique_and_inside_the_block() {
    let all: Vec<(&str, u64)> = fields::PLAYER_ATTRS.iter().chain(fields::PLAYER_HIDDEN_ATTRS.iter()).copied().collect();
    let offs: std::collections::HashSet<u64> = all.iter().map(|a| a.1).collect();
    let keys: std::collections::HashSet<&str> = all.iter().map(|a| a.0).collect();
    assert_eq!(offs.len(), all.len());
    assert_eq!(keys.len(), all.len());
    assert!(all.iter().all(|a| a.1 <= 54));
    let staff: std::collections::HashSet<&str> = fields::STAFF_ATTRS.iter().map(|a| a.0).collect();
    assert_eq!(staff.len(), fields::STAFF_ATTRS.len());
}

#[test]
fn the_reader_knows_every_scan_database_column() {
    use scoutreporter_core::scan::db_schema;
    for k in db_schema::PLAYER_ATTRIBUTE_KEYS {
        assert!(fields::PLAYER_ATTRS.iter().any(|a| a.0 == k), "player attribute {k}");
    }
    for k in db_schema::HIDDEN_KEYS {
        assert!(fields::PLAYER_HIDDEN_ATTRS.iter().any(|a| a.0 == k), "hidden {k}");
    }
    for k in db_schema::STAFF_ATTRIBUTE_KEYS {
        assert!(fields::STAFF_ATTR_KEYS.contains(&k), "staff attribute {k}");
    }
    for k in db_schema::POSITION_KEYS {
        assert!(fields::POSITIONS.iter().any(|a| a.0 == k), "position {k}");
    }
}

// ---------- the lines file ----------

pub(crate) fn sample() -> ScanResult {
    let mut player = Person {
        uid: 2_002_083_882,
        is_player: true,
        name: Some("Alex \"AW\" Williamson".to_string()),
        birth_year: 2007,
        birth_doy: 32,
        age: 20,
        nationality: name("United States"),
        club: name("Loan FC"),
        owner_club: name("Parent FC"),
        division: name("MLS"),
        team_type: 0,
        ca: 112,
        pa: 150,
        wage: 1900,
        contract_expires: Some("2030-06-30".to_string()),
        value: 950_000,
        asking_price: -1,
        professionalism: 15,
        ambition: 12,
        foot_left: 8,
        foot_right: 20,
        height: 184,
        listed: true,
        ..Person::default()
    };
    player.set_attribute("pace", 15);
    player.set_attribute("teamWork", 11);
    player.set_hidden("consistency", 13);
    player.set_position("GK", 20);

    let mut coach = Person {
        uid: 7,
        name: Some("Coach".to_string()),
        ca: 100,
        pa: 120,
        job: Some("Coach"),
        job_id: 2,
        wage: -1,
        ..Person::default()
    };
    coach.preferred_jobs.push(2);
    coach.set_staff_attribute("attacking", 14);
    coach.set_staff_attribute("workingWithYoungsters", 16);

    ScanResult {
        players: vec![player],
        staff: vec![coach],
        game: Some("FM27".to_string()),
        game_version: Some("27.0.1.0".to_string()),
        supported_version: Some("27.0".to_string()),
        version_ok: true,
        game_date: Some(Date::new(2027, 8, 14)),
        game_date_source: GameDateSource::Game,
        game_year: 2027,
        manager: Some("Me".to_string()),
        my_club: name("Parent FC"),
        ..ScanResult::default()
    }
}

fn scanned_at() -> DateTime {
    DateTime { date: Date::new(2026, 11, 12), hour: 18, minute: 0, second: 0 }
}

/// The lines of the written scan, each parsed on its own.
fn write_sample(r: &ScanResult) -> Vec<Value> {
    let mut j = JsonWriter::new();
    dump_writer::write(&mut j, r, "0.1.0", DatabaseChoice::Men, scanned_at());
    let text = j.into_string();
    assert!(text.ends_with('\n'));
    text.trim_end_matches('\n').split('\n').map(|l| serde_json::from_str(l).unwrap()).collect()
}

fn kind<'a>(lines: &'a [Value], k: &str) -> &'a Value {
    lines.iter().find(|l| l.get("kind").and_then(Value::as_str) == Some(k)).unwrap()
}

fn player(uid: u32, club: Option<&str>, in_search: bool) -> Person {
    Person { uid, is_player: true, name: Some(format!("P{uid}")), club: club.and_then(name), in_search, ..Person::default() }
}

fn uids(people: &[Person]) -> Vec<u32> {
    people.iter().map(|p| p.uid).collect()
}

fn code(e: Option<crate::ScanError>) -> Option<ErrorCode> {
    e.map(|e| e.code)
}

#[test]
fn writes_one_line_per_person_after_the_meta_line() {
    let mut r = sample();
    r.players.push(Person { uid: 3, name: Some("Line\nBreak".to_string()), ca: 50, pa: 60, ..Person::default() });
    let lines = write_sample(&r);
    assert_eq!(lines.len(), 1 + r.players.len() + r.staff.len());
    assert!(lines[0].get("kind").is_none());
    let kinds: Vec<&str> = lines[1..].iter().map(|l| l["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["player", "player", "staff"]);
    assert_eq!(lines[2]["name"], "Line\nBreak");
}

#[test]
fn writes_the_schema_and_meta() {
    let root = &write_sample(&sample())[0];
    assert_eq!(root["schema"], "scoutreporter-scan");
    assert_eq!(root["schemaVersion"], 2);
    let meta = &root["meta"];
    assert_eq!(meta["scannedAt"], "2026-11-12T18:00:00Z");
    assert_eq!(meta["gameVersion"], "27.0.1.0");
    assert_eq!(meta["versionOk"], true);
    assert_eq!(meta["gameDate"], "2027-08-14");
    assert_eq!(meta["myClub"], "Parent FC");
    assert_eq!(meta["database"], "men");
    assert_eq!(meta["searchPlayers"], 0);
    assert_eq!(meta["scope"], "full");
}

#[test]
fn a_search_only_scan_keeps_the_search_and_your_club() {
    let mut r = sample(); // one player on loan from your club (Parent FC), one coach elsewhere
    r.players.push(player(1, Some("Parent FC"), false));
    r.players.push(player(2, Some("Other FC"), true));
    r.players.push(player(3, Some("Other FC"), false));
    r.players.push(player(4, None, false));
    r.staff.push(Person { uid: 5, name: Some("S5".to_string()), club: name("Parent FC"), ..Person::default() });
    r.search_players = 1;
    assert!(dump_writer::check(&r, false, ScanScope::Search).is_none());

    r.keep_only(ScanScope::Search);
    assert_eq!(uids(&r.players), [2_002_083_882, 1, 2]);
    assert_eq!(uids(&r.staff), [5]);
    assert_eq!(write_sample(&r)[0]["meta"]["scope"], "search");
}

#[test]
fn a_search_only_scan_needs_a_search_result() {
    let mut r = sample();
    assert_eq!(code(dump_writer::check(&r, false, ScanScope::Search)), Some(ErrorCode::NoSearch));
    assert!(dump_writer::check(&r, false, ScanScope::Full).is_none());
    r.search_staff = 1;
    assert!(dump_writer::check(&r, false, ScanScope::Search).is_none());
}

#[test]
fn a_search_scan_that_read_nobody_but_found_people_has_no_search_rather_than_nothing() {
    // A search scan only reads the people it keeps: with no search and no club, it read nobody.
    let mut r = ScanResult { found_players: 395_000, found_staff: 170_000, ..ScanResult::default() };
    assert_eq!(code(dump_writer::check(&r, false, ScanScope::Search)), Some(ErrorCode::NoSearch));
    r.found_players = 0;
    r.found_staff = 0;
    assert_eq!(code(dump_writer::check(&r, false, ScanScope::Search)), Some(ErrorCode::NothingFound));
}

#[test]
fn a_club_scan_keeps_both_directions_of_a_loan_and_club_staff() {
    let mut r = sample(); // the existing player is loaned out from Parent FC
    let mine = r.my_club.clone();
    r.players.push(Person { uid: 1, is_player: true, club: mine.clone(), owner_club: name("Other FC"), ..Person::default() });
    r.players.push(Person { uid: 2, is_player: true, club: name("Other FC"), in_search: true, ..Person::default() });
    r.staff.push(Person { uid: 3, club: mine, ..Person::default() });
    r.keep_only(ScanScope::Club);
    assert!(dump_writer::check(&r, false, ScanScope::Club).is_none());
    assert_eq!(uids(&r.players), [2_002_083_882, 1]);
    assert_eq!(uids(&r.staff), [3]);
    assert_eq!(write_sample(&r)[0]["meta"]["scope"], "club");
}

#[test]
fn a_club_scan_with_no_managed_club_does_not_replace_a_scan() {
    let r = ScanResult { found_players: 5000, ..ScanResult::default() };
    assert_eq!(code(dump_writer::check(&r, true, ScanScope::Club)), Some(ErrorCode::NoClub));
}

#[test]
fn marks_people_in_fms_search_result() {
    let mut r = sample();
    r.players[0].in_search = true;
    r.players[0].club_rep = 6826;
    r.search_players = 1;
    let lines = write_sample(&r);
    assert_eq!(lines[0]["meta"]["searchPlayers"], 1);
    assert_eq!(lines[0]["meta"]["searchStaff"], 0);
    assert_eq!(kind(&lines, "player")["inSearch"], true);
    assert_eq!(kind(&lines, "player")["clubReputation"], 6826);
    assert!(kind(&lines, "staff").get("inSearch").is_none());
}

#[test]
fn writes_players_in_our_keys() {
    let lines = write_sample(&sample());
    let p = kind(&lines, "player");
    assert_eq!(p["uid"], 2_002_083_882u32);
    assert_eq!(p["name"], "Alex \"AW\" Williamson");
    assert_eq!(p["birthDate"], "2007-02-01");
    assert_eq!(p["ownerClub"], "Parent FC");
    assert_eq!(p["attributes"]["pace"], 15);
    assert_eq!(p["attributes"]["teamWork"], 11);
    assert_eq!(p["hidden"]["consistency"], 13);
    assert_eq!(p["positions"]["GK"], 20);
    assert_eq!(p["personality"]["professionalism"], 15);
    assert!(p["personality"]["loyalty"].is_null());
    assert_eq!(p["value"], 950_000);
    assert!(p["askingPrice"].is_null());
    assert_eq!(p["transferStatus"]["listed"], true);
}

#[test]
fn writes_players_field_by_field() {
    // The whole line for the sample player, field order included (keyed sets in key order).
    let lines = {
        let mut j = JsonWriter::new();
        dump_writer::write(&mut j, &sample(), "0.1.0", DatabaseChoice::Men, scanned_at());
        j.into_string()
    };
    let player_line = lines.split('\n').nth(1).unwrap();
    assert_eq!(
        player_line,
        r#"{"kind":"player","uid":2002083882,"name":"Alex \"AW\" Williamson","birthDate":"2007-02-01","age":20,"nationality":"United States","club":"Loan FC","division":"MLS","ca":112,"pa":150,"wage":1900,"contractExpires":"2030-06-30","personality":{"ambition":12,"loyalty":null,"professionalism":15,"adaptability":null,"pressure":null,"sportsmanship":null,"temperament":null,"controversy":null},"reputation":{"current":0,"world":0},"ownerClub":"Parent FC","teamType":0,"positions":{"GK":20},"foot":{"left":8,"right":20},"height":184,"value":950000,"askingPrice":null,"transferStatus":{"listed":true,"loanListed":false,"notForSale":false,"setForRelease":false},"attributes":{"teamWork":11,"pace":15},"hidden":{"consistency":13}}"#
    );
    let meta_line = lines.split('\n').next().unwrap();
    assert_eq!(
        meta_line,
        r#"{"schema":"scoutreporter-scan","schemaVersion":2,"meta":{"scannedAt":"2026-11-12T18:00:00Z","readerVersion":"0.1.0","game":"FM27","gameVersion":"27.0.1.0","supportedVersion":"27.0","versionOk":true,"gameDate":"2027-08-14","gameDateSource":"game","gameYear":2027,"manager":"Me","myClub":"Parent FC","database":"men","currency":"GBP","unreadFraction":0,"searchPlayers":0,"searchStaff":0,"scope":"full"}}"#
    );
}

#[test]
fn writes_staff_with_numeric_attributes() {
    let lines = write_sample(&sample());
    let s = kind(&lines, "staff");
    assert_eq!(s["job"], "Coach");
    assert_eq!(s["preferredJobs"][0], 2);
    assert_eq!(s["attributes"]["attacking"], 14);
    assert!(s["wage"].is_null());
    assert!(s["jobPreferences"].is_null());
}

#[test]
fn never_writes_an_empty_scan() {
    let empty = ScanResult::default();
    assert_eq!(code(dump_writer::check(&empty, false, ScanScope::Full)), Some(ErrorCode::NothingFound));
    assert_eq!(code(dump_writer::check(&empty, true, ScanScope::Full)), Some(ErrorCode::NothingFound));
}

#[test]
fn a_thinned_out_scan_only_replaces_nothing() {
    let mut r = sample();
    r.unread_fraction = 0.2;
    let e = dump_writer::check(&r, true, ScanScope::Full).unwrap();
    assert_eq!(e.code, ErrorCode::TooMuchUnread);
    assert!(e.message.starts_with("The scan could not read 20% of FM's memory"));
    assert!(dump_writer::check(&r, false, ScanScope::Full).is_none());
    r.unread_fraction = 0.05;
    assert!(dump_writer::check(&r, true, ScanScope::Full).is_none());
}

fn temp_dir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sr-reader-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn writes_atomically_through_a_temp_file() {
    let dir = temp_dir();
    let path = dir.join(dump_writer::FILE_NAME);
    dump_writer::write_file(&path, &sample(), "0.1.0", DatabaseChoice::Both, DateTime::utc_now()).unwrap();
    assert!(path.exists());
    assert!(!dir.join("scan.ndjson.tmp").exists());
    let text = std::fs::read_to_string(&path).unwrap();
    let first: Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
    assert_eq!(first["meta"]["database"], "both");
    // The same bytes as writing person by person.
    let mut j = JsonWriter::new();
    let mut r = sample();
    for i in 0..3000u32 {
        r.players.push(player(10_000 + i, Some("Club"), i % 3 == 0));
    }
    dump_writer::write(&mut j, &r, "0.1.0", DatabaseChoice::Both, scanned_at());
    dump_writer::write_file(&path, &r, "0.1.0", DatabaseChoice::Both, scanned_at()).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), j.into_bytes());
    std::fs::remove_dir_all(&dir).unwrap();
}

// ---------- diagnostics ----------

#[test]
fn writes_the_diagnostics_report() {
    let dir = temp_dir();
    let path = dir.join("diagnostics.txt");
    diagnostics::write_diagnostics(&path, &sample(), "0.1.0").unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("Players: 1"));
    assert!(text.contains("Alex \"AW\" Williamson"));
    assert!(text.contains("Sample staff:"));
    std::fs::remove_dir_all(&dir).unwrap();
}

// ---------- the scan database ----------

#[test]
fn fills_a_scan_database_made_from_the_core_schema() {
    let dir = temp_dir();
    let db = dir.join("scan.sqlite");
    let path = db.to_string_lossy().into_owned();
    crate::sqlite::create_scan_db(&path).unwrap();
    let mut r = sample();
    r.players.push(player(1, Some("Loan FC"), false));
    let meta = dump_writer::meta_json(&r, "0.1.0", DatabaseChoice::Men, scanned_at());
    let mut w = crate::sqlite::SqliteWriter::open(&path).unwrap();
    w.write(&r.players, &r.staff, meta).unwrap();
    drop(w);

    let conn = rusqlite::Connection::open(&db).unwrap();
    let count = |sql: &str| conn.query_row(sql, [], |row| row.get::<_, i64>(0)).unwrap();
    assert_eq!(count("SELECT count(*) FROM player"), 2);
    assert_eq!(count("SELECT count(*) FROM staff"), 1);
    // Owner club first (as the app's import), then the club with its division.
    let clubs: Vec<(i64, String, Option<String>)> = conn
        .prepare("SELECT id, name, division FROM club ORDER BY id")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(clubs, vec![(1, "Parent FC".to_string(), None), (2, "Loan FC".to_string(), Some("MLS".to_string())), (3, "Loan FC".to_string(), None)]);
    type Row = (Option<i64>, Option<i64>, Option<i64>, Option<i64>, Option<i64>, i64);
    let (owner, club, pace, gk, wage, flags): Row = conn
        .query_row("SELECT owner_club_id, club_id, a_pace, pos_GK, wage, transfer_flags FROM player WHERE uid = 2002083882", [], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?))
        })
        .unwrap();
    assert_eq!((owner, club, pace, gk, wage, flags), (Some(1), Some(2), Some(15), Some(20), Some(1900), 1));
    let (job, prefs, wwy, wage): (String, String, i64, Option<i64>) = conn
        .query_row("SELECT job, preferred_jobs, a_workingWithYoungsters, wage FROM staff WHERE uid = 7", [], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .unwrap();
    assert_eq!((job.as_str(), prefs.as_str(), wwy, wage), ("Coach", "2", 16, None));
    let schema: String = conn.query_row("SELECT value FROM meta WHERE key = 'schema'", [], |row| row.get(0)).unwrap();
    assert_eq!(schema, "scoutreporter-scan");
    drop(conn);
    std::fs::remove_dir_all(&dir).unwrap();
}

// ---------- FM's search list ----------

mod search_entries {
    use crate::scanner::{EntryLink, SEARCH_ENTRY_BYTES, search_entry_link};

    const PINNED: [EntryLink; 2] = [EntryLink::Person(0x00), EntryLink::Uid(0x24)];
    // Person addresses and their UIDs (the scan's person_to_uid), plus UIDs of people it knows.
    const PEOPLE: [(u64, u32); 4] = [(0x2_7000_1000, 2000447273), (0x2_7000_2000, 2000433203), (0x2_7000_3000, 2000299145), (0x2_7000_4000, 2000094715)];

    fn person(a: u64) -> Option<u32> {
        PEOPLE.iter().find(|p| p.0 == a).map(|p| p.1)
    }
    fn known(uid: u32) -> bool {
        PEOPLE.iter().any(|p| p.1 == uid)
    }
    fn put(e: &mut [u8], at: usize, bytes: &[u8]) {
        e[at..at + bytes.len()].copy_from_slice(bytes);
    }
    /// An FM 27.0/27.1 entry: the person pointer first.
    fn entry_27_1(person: u64) -> Vec<u8> {
        let mut e = vec![0u8; SEARCH_ENTRY_BYTES];
        put(&mut e, 0, &person.to_le_bytes());
        e
    }
    /// An FM 27.2 entry (as read on 10-12-2026): a one-item vector (begin, end, end) of heap
    /// pointers, two words of flags, then the UID at +0x24.
    fn entry_27_2(uid: u32, uid_at: usize) -> Vec<u8> {
        let mut e = vec![0u8; SEARCH_ENTRY_BYTES];
        put(&mut e, 0x00, &0x0274_CD85_BE60_u64.to_le_bytes());
        put(&mut e, 0x08, &0x0274_CD85_BE68_u64.to_le_bytes());
        put(&mut e, 0x10, &0x0274_CD85_BE68_u64.to_le_bytes());
        put(&mut e, 0x18, &0x076C_0001_07F5_8220u64.to_le_bytes());
        put(&mut e, 0x20, &0x0006_D4CFu32.to_le_bytes());
        put(&mut e, 0x28, &0xFFFF_FFFF_0000_0000u64.to_le_bytes());
        put(&mut e, uid_at, &uid.to_le_bytes());
        e
    }

    #[test]
    fn reads_27_1_entries_by_the_person_pointer() {
        let entries: Vec<Vec<u8>> = PEOPLE.iter().map(|p| entry_27_1(p.0)).collect();
        let (link, uids) = search_entry_link(&entries, &PINNED, person, known).unwrap();
        assert_eq!(link, EntryLink::Person(0));
        assert_eq!(uids, PEOPLE.map(|p| p.1).to_vec(), "in FM's order");
    }

    #[test]
    fn reads_27_2_entries_by_the_uid() {
        let entries: Vec<Vec<u8>> = PEOPLE.iter().map(|p| entry_27_2(p.1, 0x24)).collect();
        let (link, uids) = search_entry_link(&entries, &PINNED, person, known).unwrap();
        assert_eq!(link, EntryLink::Uid(0x24));
        assert_eq!(uids, PEOPLE.map(|p| p.1).to_vec());
    }

    #[test]
    fn finds_the_uid_when_a_patch_moves_it() {
        let entries: Vec<Vec<u8>> = PEOPLE.iter().map(|p| entry_27_2(p.1, 0x34)).collect();
        let (link, uids) = search_entry_link(&entries, &PINNED, person, known).unwrap();
        assert_eq!(link, EntryLink::Uid(0x34));
        assert_eq!(uids.len(), 4);
    }

    #[test]
    fn a_pinned_link_wins_a_tie() {
        // Both the pointer at +0 and the UID at +0x24 lead to the person: the first pin is used.
        let entries: Vec<Vec<u8>> = PEOPLE
            .iter()
            .map(|p| {
                let mut e = entry_27_1(p.0);
                put(&mut e, 0x24, &p.1.to_le_bytes());
                e
            })
            .collect();
        assert_eq!(search_entry_link(&entries, &PINNED, person, known).unwrap().0, EntryLink::Person(0));
    }

    #[test]
    fn a_list_that_is_not_people_is_ignored() {
        // Three of four entries unreadable (empty) or leading nowhere: under 90%.
        let entries = vec![entry_27_2(PEOPLE[0].1, 0x24), Vec::new(), entry_27_2(12345, 0x24), entry_27_1(0x1234_5678)];
        assert_eq!(search_entry_link(&entries, &PINNED, person, known), None);
        assert_eq!(search_entry_link(&[], &PINNED, person, known), None);
    }
}
