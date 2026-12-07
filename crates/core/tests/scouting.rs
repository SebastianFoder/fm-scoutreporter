//! Port of scouting/scouting.test.ts.

mod common;
use common::fixture;
use scoutreporter_core::PlayerAttributes;
use scoutreporter_core::best_xi::money::Valuation;
use scoutreporter_core::parser::csv_parser::parse_players_csv;
use scoutreporter_core::position_slots::PositionSlot;
use scoutreporter_core::scan::convert::scan_player_to_attributes;
use scoutreporter_core::scan::schema::ScanPlayer;
use scoutreporter_core::scan_scope::ScanScope;
use scoutreporter_core::scouting::criteria::{
    CriterionKey, PlayerCriteria, active_criteria, criteria_from_params, empty_criteria, match_criteria,
    without_criterion, write_criteria,
};
use scoutreporter_core::scouting::dataset::{DatasetKind, csv_scope, describe_dataset, scan_scope};
use scoutreporter_core::scouting::fee::{FeeStatus, fee_status, fee_within};
use scoutreporter_core::scouting::shortlists::{EntryStatus, ScoutingStore, empty_store, parse_store, resolve_entries};
use scoutreporter_core::storage::{CsvOrigin, CsvOriginKind, ImportSource};
use scoutreporter_core::url_params::UrlParams;
use serde_json::json;
use std::collections::HashMap;

fn player(f: impl FnOnce(&mut PlayerAttributes)) -> PlayerAttributes {
    let mut p = PlayerAttributes {
        player: "P".into(),
        unique_id: "1".into(),
        position: "D (R)".into(),
        age: 20,
        ..Default::default()
    };
    f(&mut p);
    p
}

fn with_value(v: &str) -> PlayerAttributes {
    player(|p| p.transfer_value_range = Some(v.into()))
}

#[test]
fn a_csv_fee_of_0_or_blank_is_unknown_not_free_a_scans_clubless_player_is_free() {
    // FM writes €0 for contracted players it has no valuation for.
    let rows = parse_players_csv(&fixture("attribute-fm27-hidden.csv"));
    let contracted = rows.iter().find(|p| p.wage.is_some() && p.transfer_value_range.is_none());
    let contracted = contracted.expect("fixture has a contracted player with no valuation");
    assert_eq!(fee_status(contracted), FeeStatus::Unknown);
    assert!(rows.iter().all(|p| fee_status(p) != FeeStatus::Free), "a CSV never confirms a free agent");

    assert_eq!(fee_status(&with_value(" n/a ")), FeeStatus::Unknown);
    assert_eq!(fee_status(&with_value("Not for Sale")), FeeStatus::NotForSale);
    assert_eq!(fee_status(&with_value("€0 - €75K")), FeeStatus::Range { low: 0.0, high: 75_000.0 });

    let scan: ScanPlayer = serde_json::from_value(json!({
        "uid": 7, "name": "Free Man", "birthDate": null, "age": 24, "nationality": null, "club": null, "division": null,
        "ca": 100, "pa": 120, "wage": null, "contractExpires": null, "personality": { "professionalism": null },
        "reputation": { "current": 0, "world": 0 }, "positions": { "DR": 20 }, "foot": { "left": 10, "right": 20 },
        "height": null, "value": 0, "askingPrice": null,
        "transferStatus": { "listed": false, "loanListed": false, "notForSale": false, "setForRelease": false },
        "attributes": {}, "hidden": {}
    }))
    .expect("scan player");
    assert_eq!(fee_status(&scan_player_to_attributes(&scan)), FeeStatus::Free);
    let at_club = ScanPlayer { club: Some("Some FC".into()), ..scan };
    assert_eq!(fee_status(&scan_player_to_attributes(&at_club)), FeeStatus::Unknown);
}

#[test]
fn a_fee_limit_keeps_unknown_fees_out_unless_asked_and_never_fits_not_for_sale() {
    let mid = Valuation::Mid;
    assert!(!fee_within(FeeStatus::Unknown, 1e6, false, mid));
    assert!(fee_within(FeeStatus::Unknown, 1e6, true, mid));
    assert!(fee_within(FeeStatus::Free, 0.0, false, mid));
    assert!(!fee_within(FeeStatus::NotForSale, 1e9, true, mid));
    assert!(fee_within(FeeStatus::Range { low: 500_000.0, high: 1_500_000.0 }, 1e6, false, mid));
    assert!(!fee_within(FeeStatus::Range { low: 500_000.0, high: 2_500_000.0 }, 1e6, false, mid));
}

fn at(position: &str) -> PlayerAttributes {
    player(|p| p.position = position.into())
}

#[test]
fn position_criteria_use_natural_positions() {
    let m = match_criteria(&PlayerCriteria { positions: vec![PositionSlot::DR], ..empty_criteria() });
    assert!(m.matches(&at("D/WB (R)")));
    assert!(m.matches(&at("D (RL), M (L)")));
    assert!(!m.matches(&at("WB (R)")), "a wing-back is not a natural DR");
    assert!(!m.matches(&at("D (C)")));
    let wb =
        match_criteria(&PlayerCriteria { positions: vec![PositionSlot::DR, PositionSlot::WBR], ..empty_criteria() });
    assert!(wb.matches(&at("WB (R)")));
}

#[test]
fn age_fee_and_wage_criteria_on_the_sample_data() {
    let rows = parse_players_csv(&fixture("attribute.csv"));
    let count = |c: PlayerCriteria| {
        let m = match_criteria(&c);
        rows.iter().filter(|p| m.matches(p)).collect::<Vec<_>>()
    };
    let under1m = count(PlayerCriteria { max_fee: Some(1_000_000.0), ..empty_criteria() });
    let with_unknown =
        count(PlayerCriteria { max_fee: Some(1_000_000.0), include_unknown_fee: true, ..empty_criteria() });
    let unknown = rows.iter().filter(|p| fee_status(p) == FeeStatus::Unknown).count();
    assert!(unknown > 0);
    assert_eq!(with_unknown.len(), under1m.len() + unknown);
    assert!(under1m.iter().all(|p| matches!(fee_status(p), FeeStatus::Range { .. })));

    let wages = count(PlayerCriteria { max_wage: Some(1000.0), ..empty_criteria() });
    assert!(!wages.is_empty() && wages.iter().all(|p| p.wage.is_some()));
    let teens = count(PlayerCriteria { min_age: Some(17.0), max_age: Some(18.0), ..empty_criteria() });
    assert!(teens.iter().all(|p| p.age >= 17 && p.age <= 18));
}

#[test]
fn criteria_round_trip_through_url_parameters_and_chips_remove_one_at_a_time() {
    let c = PlayerCriteria {
        positions: vec![PositionSlot::DR, PositionSlot::WBR],
        min_age: Some(18.0),
        max_age: Some(23.0),
        max_fee: Some(2_000_000.0),
        include_unknown_fee: true,
        max_wage: Some(5000.0),
        include_unknown_wage: false,
    };
    let mut sp = UrlParams::parse("sort=age&q=smith&pos=GK");
    write_criteria(&mut sp, &c);
    assert_eq!(sp.get("sort"), Some("age"), "other parameters are kept");
    assert_eq!(criteria_from_params(&sp), c);
    assert_eq!(
        active_criteria(&c),
        [CriterionKey::Positions, CriterionKey::Age, CriterionKey::Fee, CriterionKey::Wage]
    );
    let no_fee = without_criterion(&c, CriterionKey::Fee);
    assert_eq!(no_fee.max_fee, None);
    assert!(!no_fee.include_unknown_fee);
    assert_eq!(
        criteria_from_params(&UrlParams::parse("pos=XX,dr&ageMin=abc&fee=-5")),
        PlayerCriteria { positions: vec![PositionSlot::DR], ..empty_criteria() }
    );
}

fn origin(kind: CsvOriginKind, name: &str, career: &str) -> CsvOrigin {
    CsvOrigin { kind, name: name.into(), imported_at: String::new(), career: career.into() }
}

fn scan_source(f: impl FnOnce(&mut ImportSource)) -> ImportSource {
    let mut s = ImportSource { label: "x".into(), ..Default::default() };
    f(&mut s);
    s
}

#[test]
fn dataset_scope_careers_are_separate_and_the_sample_is_its_own() {
    assert_eq!(csv_scope(&origin(CsvOriginKind::Csv, "a.csv", "Wrexham")), "csv:wrexham");
    assert_eq!(csv_scope(&origin(CsvOriginKind::Csv, "b.csv", " wrexham ")), "csv:wrexham");
    assert_ne!(csv_scope(&origin(CsvOriginKind::Csv, "a.csv", "Ajax")), "csv:wrexham");
    assert_eq!(csv_scope(&origin(CsvOriginKind::Sample, "attribute", "Wrexham")), "sample:attribute");

    let career = |manager: &str, club: &str| {
        scan_scope(&scan_source(|s| {
            s.label = String::new();
            s.game = Some("FM27".into());
            s.manager = Some(manager.into());
            s.database = Some("men".into());
            s.my_club = Some(club.into());
        }))
    };
    let a = career("Jane Doe", "Ajax");
    assert_eq!(a, career("Jane Doe", "PSV"), "a manager's job change stays in the career");
    assert_ne!(a, career("Sam Roe", "Ajax"));

    assert_eq!(
        describe_dataset(5000, Some(&scan_source(|s| s.total = Some(400_000))), None).kind,
        DatasetKind::ScanSubset
    );
    let search = scan_source(|s| {
        s.search = Some(100);
        s.scan_scope = Some(ScanScope::Search);
    });
    assert_eq!(describe_dataset(120, Some(&search), None).kind, DatasetKind::ScanSearch);
    let club_src = scan_source(|s| {
        s.club_only = Some(true);
        s.sample = Some(true);
        s.total = Some(120);
    });
    let club = describe_dataset(10, Some(&club_src), None);
    assert_eq!(club.kind, DatasetKind::ScanClub);
    assert_eq!(club.scope, "scan-sample");
    assert_eq!(describe_dataset(300, Some(&scan_source(|s| s.total = Some(300))), None).kind, DatasetKind::ScanFull);
    assert_eq!(
        describe_dataset(40, None, Some(&origin(CsvOriginKind::Sample, "attribute", "Default"))).kind,
        DatasetKind::Sample
    );
}

#[test]
fn shortlists_same_id_in_two_careers_never_collides_missing_players_keep_their_snapshot() {
    let p = player(|p| {
        p.unique_id = "42".into();
        p.player = "Right Back".into();
        p.transfer_value_range = Some("€1M".into());
    });
    let mut store = empty_store();
    let ajax = store.create_shortlist("DR targets", "csv:ajax", "Ajax", "t0");
    store.add_to_shortlist(&ajax.id, &p, "seen1", "t1");
    store.add_to_shortlist(&ajax.id, &p, "seen1", "t1");
    assert_eq!(store.shortlists[0].entries.len(), 1, "adding twice keeps one entry");
    store.update_entry(&ajax.id, "42", Some(EntryStatus::Compare), Some("quick"));

    let psv = store.create_shortlist("DR targets", "csv:psv", "PSV", "t2");
    assert_eq!(store.active_shortlist("csv:psv").map(|l| l.id.clone()), Some(psv.id.clone()));
    assert_eq!(store.active_shortlist("csv:ajax").map(|l| l.id.clone()), Some(store.shortlists[0].id.clone()));

    // Loading PSV data with a different player under ID 42 does not touch the Ajax list.
    let someone = player(|p| {
        p.unique_id = "42".into();
        p.player = "Someone Else".into();
    });
    let other: HashMap<&str, &PlayerAttributes> = [("42", &someone)].into_iter().collect();
    store.refresh_seen("csv:psv", |id| other.get(id).copied(), "seen2");
    let ajax_list = store.shortlists.iter().find(|l| l.scope == "csv:ajax").unwrap();
    assert_eq!(ajax_list.entries[0].snapshot.name, "Right Back");
    assert!(
        resolve_entries(ajax_list, "csv:psv", |id| other.get(id).copied())[0].player.is_none(),
        "another scope's list never resolves"
    );

    // Back on Ajax data without the player: kept, with note, status and last-seen.
    let resolved = resolve_entries(ajax_list, "csv:ajax", |_| None::<&PlayerAttributes>);
    assert!(resolved[0].player.is_none());
    assert_eq!(resolved[0].entry.note, "quick");
    assert_eq!(resolved[0].entry.last_seen_at, "seen1");

    let before = store.clone();
    let changed = store.refresh_seen("csv:ajax", |id| if id == "42" { Some(&p) } else { None }, "seen1");
    assert!(!changed, "nothing changed (no write)");
    assert_eq!(store, before);

    store.remove_from_shortlist(&ajax.id, "42");
    assert_eq!(store.shortlists.iter().find(|l| l.id == ajax.id).unwrap().entries.len(), 0);
}

#[test]
fn the_store_survives_a_reload_and_drops_what_it_cannot_read() {
    let mut store = ScoutingStore::default();
    let list = store.create_shortlist("A", "sample:attribute", "", "t");
    store.add_to_shortlist(&list.id, &player(|p| p.unique_id = "9".into()), "s", "t");
    store.save_view("U21 DR", "pos=DR&ageMax=21", "t");
    store.save_view("u21 dr", "pos=DR&ageMax=20", "t");
    assert_eq!(store.views.len(), 1, "same name updates the view");
    assert_eq!(store.views[0].query, "pos=DR&ageMax=20");
    let json = serde_json::to_value(&store).unwrap();
    assert_eq!(parse_store(&json), store);
    assert_eq!(serde_json::from_value::<ScoutingStore>(json).unwrap(), store);
    assert_eq!(parse_store(&json!({ "version": 2 })), empty_store());
    assert!(
        parse_store(&json!({ "version": 1, "shortlists": [{ "id": "x" }, null], "views": [{ "id": 1 }] }))
            .shortlists
            .is_empty()
    );
}
