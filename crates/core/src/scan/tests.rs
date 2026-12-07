//! Port of scan/scan.test.ts.

use super::convert::*;
use super::growth::*;
use super::schema::*;
use crate::attributes::AttributeKey;
use serde_json::{Value, json};

const SAMPLE_JSON: &str = include_str!("../../../../packages/core/fixtures/scan-sample.json");

fn sample() -> ScanFile {
    parse_scan_file(SAMPLE_JSON).expect("the sample scan parses")
}

fn positions(pairs: &[(&str, u8)]) -> ScanPositions {
    ScanPositions::from_pairs(pairs.iter().copied())
}

#[test]
fn the_sample_fixture_is_a_valid_scan_and_round_trips() {
    let value: Value = serde_json::from_str(SAMPLE_JSON).unwrap();
    assert!(assert_scan_file(&value).is_ok());
    assert!(assert_scan_file(&json!({ "schema": "other" })).unwrap_err().contains("Not a Scout Reporter scan"));
    let mut v99 = value.clone();
    v99["schemaVersion"] = json!(99);
    let err = assert_scan_file(&v99).unwrap_err();
    assert!(err.contains("not supported"), "{err}");
    assert!(err.contains("version 99 "), "{err}");

    // Exactly the same JSON after a round trip through the Rust types.
    let scan = sample();
    assert_eq!(scan.schema_version, SCAN_SCHEMA_VERSION);
    assert_eq!(serde_json::to_value(&scan).unwrap(), value);
}

#[test]
fn optional_fields_round_trip() {
    let mut p = sample().players[0].clone();
    p.owner_club = Some("Parent FC".into());
    p.female = true;
    p.in_search = true;
    p.club_reputation = Some(4000);
    p.nation_id = Some(7);
    p.team_type = None;
    p.positions = positions(&[("GK", 20), ("SW", 1)]);
    p.hidden = ScanHidden::default();
    let v = serde_json::to_value(&p).unwrap();
    assert_eq!(v["ownerClub"], json!("Parent FC"));
    assert_eq!(v["female"], json!(true));
    assert_eq!(v["inSearch"], json!(true));
    assert_eq!(v["positions"], json!({ "GK": 20, "SW": 1 }));
    assert_eq!(v["hidden"], json!({}));
    assert!(v.get("teamType").is_none());
    assert_eq!(serde_json::from_value::<ScanPlayer>(v).unwrap(), p);
    // Absent when false.
    let plain = serde_json::to_value(sample().players[1].clone()).unwrap();
    assert!(plain.get("female").is_none() && plain.get("inSearch").is_none() && plain.get("ownerClub").is_none());
}

#[test]
fn writes_fms_position_string_from_position_ratings() {
    assert_eq!(position_string(&positions(&[("GK", 20)])), "GK");
    assert_eq!(position_string(&positions(&[("DR", 20), ("DC", 16), ("WBR", 15), ("DM", 12)])), "D (RC), WB (R)");
    assert_eq!(
        position_string(&positions(&[("MC", 18), ("DM", 15), ("AML", 17), ("AMR", 19), ("AMC", 15), ("ST", 15)])),
        "DM, M (C), AM (RLC), ST"
    );
    // Nothing at 15+: the best-rated position.
    assert_eq!(position_string(&positions(&[("MC", 12), ("DM", 9)])), "M (C)");
    assert_eq!(position_string(&positions(&[])), "");
    use crate::fm27::ca_costs::PositionGroup;
    assert_eq!(
        crate::fm27::positions::parse_position_groups(&position_string(&positions(&[("DR", 20), ("DC", 16), ("WBR", 15)]))),
        vec![PositionGroup::CB, PositionGroup::FB, PositionGroup::WB]
    );
}

#[test]
fn formats_foot_ratings_and_dates_like_the_export() {
    assert_eq!(foot_word(20), "Very Strong");
    assert_eq!(foot_word(10), "Reasonable");
    assert_eq!(foot_word(1), "Very Weak");
    assert_eq!(fm_date(Some("2030-06-30")), "30/06/2030");
    assert_eq!(fm_date(None), "");
    assert_eq!(exact_money(4138), "£4,138");
    assert_eq!(exact_money(1_234_567), "£1,234,567");
    assert_eq!(exact_money(999), "£999");
    assert!(is_eu_nation(Some(" Netherlands ")));
    assert!(!is_eu_nation(Some("England")));
    assert!(!is_eu_nation(None));
}

#[test]
fn converts_a_scanned_player_into_an_import_row() {
    let scan = sample();
    let p = &scan.players[0];
    let raw = scan_player_to_attributes(p);
    assert_eq!(raw.unique_id, p.uid.to_string());
    assert_eq!(raw.player, p.name);
    assert_eq!(raw.current_ability, Some(p.ca));
    assert_eq!(raw.potential_ability, Some(p.pa));
    assert_eq!(raw.attr(AttributeKey::Pace), p.attributes.value(AttributeKey::Pace));
    assert_eq!(raw.attr(AttributeKey::TeamWork), p.attributes.value(AttributeKey::TeamWork));
    assert_eq!(raw.wage.as_deref(), Some("£4,138 p/w"));
    assert_eq!(raw.position, "GK");
    assert_eq!(raw.expires, "30/06/2030");
    assert_eq!(raw.right_foot, "Very Strong");
    assert!(raw.eu_national);
    assert_eq!(raw.free_agent, None);
    assert!(raw.transfer_value_range.as_deref().is_some_and(|v| v.starts_with('£')));
    use crate::best_xi::money::{TransferValue, parse_transfer_value, parse_weekly_wage};
    assert_eq!(parse_weekly_wage(raw.wage.as_deref()), p.wage.map(|w| w as f64));
    // Formatted to 2-3 significant figures, so within 1%.
    match parse_transfer_value(raw.transfer_value_range.as_deref()) {
        TransferValue::Range { low, .. } => {
            let v = p.value.unwrap() as f64;
            assert!((low - v).abs() / v < 0.01, "{low} vs {v}");
        }
        other => panic!("expected a range, got {other:?}"),
    }
    let scores = crate::fm27::player_scores::fm27_player_scores(&crate::player::Player::new(raw));
    assert!(scores.best.score > 0.0);
}

#[test]
fn filters_players_by_club_for_squad_mode() {
    let scan = sample();
    let club = scan.players[0].club.clone().unwrap();
    let squad = scan_players(&scan.players, &ScanFilter { club: Some(club) });
    assert!(!squad.is_empty() && squad.len() < scan.players.len());
    assert_eq!(scan_players(&scan.players, &ScanFilter::default()).len(), scan.players.len());
}

#[test]
fn lists_the_players_a_club_has_out_on_loan() {
    let scan = sample();
    let club = scan.players[0].club.clone().unwrap();
    let loanee_uid = scan.players.iter().find(|p| p.club.as_deref() != Some(&club)).unwrap().uid;
    let players: Vec<ScanPlayer> = scan
        .players
        .iter()
        .map(|p| if p.uid == loanee_uid { ScanPlayer { owner_club: Some(club.clone()), ..p.clone() } } else { p.clone() })
        .collect();
    assert_eq!(scan_loaned_out(&players, &club), vec![loanee_uid.to_string()]);
    assert!(
        !scan_players(&players, &ScanFilter { club: Some(club.clone()) }).iter().any(|p| p.unique_id == loanee_uid.to_string())
    );
    assert!(scan_loaned_out(&scan.players, &club).is_empty());
}

#[test]
fn converts_scanned_staff_with_exact_ratings_and_a_preferred_job() {
    let scan = sample();
    let coach = scan.staff.iter().find(|s| s.preferred_jobs.contains(&2)).unwrap();
    assert_eq!(preferred_job_name(coach), "Coach");
    let member = scan_staff_to_member(coach);
    assert_eq!(member.preferred_job, "Coach");
    assert!(!crate::staff::staff_roles::roles_for_job(&member.preferred_job).is_empty());
    let attacking = member.attributes[crate::staff::staff_attributes::StaffAttributeKey::Attacking].unwrap();
    assert!(attacking.exact);
    assert_eq!(Some(attacking.value as u8), coach.attributes.get_by_name("attacking"));
    assert!(crate::staff::staff_roles::score_staff(&member).best.is_some());
    assert_eq!(scan_staff_to_member(&ScanStaff { club: None, ..coach.clone() }).status, "FrA");
    assert_eq!(scan_staff(&scan.staff).len(), scan.staff.len());
    // The scan's staff keys are the app's staff attribute keys.
    let mut ours: Vec<&str> = ScanStaffAttributes::KEYS.to_vec();
    let mut app: Vec<&str> = scan_staff_columns().iter().map(|k| k.as_str()).collect();
    ours.sort();
    app.sort();
    assert_eq!(ours, app);
    let scout = ScanStaff { preferred_jobs: vec![], job: Some("Scout".into()), ..coach.clone() };
    assert_eq!(preferred_job_name(&scout), "Scout");
    // Group 7 has no name: the next group, else the job.
    let unnamed = ScanStaff { preferred_jobs: vec![7, 4], ..coach.clone() };
    assert_eq!(preferred_job_name(&unnamed), "Scout");
}

fn with_changes(scan: &ScanFile, change: impl Fn(&ScanPlayer, usize) -> ScanPlayer) -> ScanFile {
    let mut out = scan.clone();
    out.meta.game_date = Some("2028-08-14".into());
    out.players = scan.players.iter().enumerate().map(|(i, p)| change(p, i)).collect();
    out
}

#[test]
fn compares_two_scans_per_player() {
    let scan = sample();
    let first = scan.players[0].clone();
    let pace = first.attributes.value(AttributeKey::Pace);
    let finishing = first.attributes.value(AttributeKey::Finishing);
    let mut later = with_changes(&scan, |p, i| {
        if i != 0 {
            return p.clone();
        }
        let mut q = p.clone();
        q.ca += 12;
        q.attributes.set(AttributeKey::Pace, Some(pace + 2));
        q.attributes.set(AttributeKey::Finishing, Some(finishing - 1));
        q
    });
    later.players.push(ScanPlayer { uid: 999_999_999, name: "Newgen".into(), ..scan.players[1].clone() });

    let report = compare_scans(&scan, &later);
    assert_eq!(report.rows.len(), scan.players.len());
    assert_eq!(report.new_players.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Newgen"]);
    assert_eq!(report.days, Some(366)); // 2027-08-14 to 2028-08-14 (leap year)

    let grown = report.rows.iter().find(|r| r.player.uid == first.uid).unwrap();
    assert_eq!(grown.ca_change, 12);
    assert_eq!(grown.attribute_change, 1);
    assert_eq!(grown.changes[0], AttributeChange { key: AttributeKey::Pace, from: pace, to: pace + 2 });
    assert_eq!(
        serde_json::to_value(grown.changes[0]).unwrap(),
        json!({ "key": "pace", "from": pace, "to": pace + 2 })
    );

    let filtered = filter_growth(&report.rows, &GrowthFilter { min_ca_gain: Some(10), ..Default::default() });
    assert_eq!(filtered.iter().map(|r| r.player.uid).collect::<Vec<_>>(), [first.uid]);
    let all: Vec<&PlayerGrowth> = report.rows.iter().collect();
    assert_eq!(sort_growth(&all, GrowthSort::CaChange, SortDir::Desc)[0].player.uid, first.uid);
    assert_eq!(sort_growth(&all, GrowthSort::CaChange, SortDir::Asc).last().unwrap().player.uid, first.uid);
    let by_name = sort_growth(&all, GrowthSort::Name, SortDir::Asc);
    // `localeCompare` order, as on the website: accents do not count first ("André" before "Andreas").
    assert!(by_name.windows(2).all(|w| crate::text::compare_names(&w[0].player.name, &w[1].player.name).is_le()));
    let pos = |name: &str| by_name.iter().position(|r| r.player.name == name);
    if let (Some(a), Some(b)) = (pos("André Lopes"), pos("Andreas Engmark")) {
        assert!(a < b);
    }
}

#[test]
fn days_between_dates() {
    assert_eq!(days_between(Some("2027-08-14"), Some("2028-08-14")), Some(366));
    assert_eq!(days_between(Some("2027-08-14"), None), None);
    assert_eq!(days_between(Some("2026-11-12T18:00:00Z"), Some("2026-11-13T06:00:00.5Z")), Some(1));
    assert_eq!(days_between(Some("bad"), Some("2028-08-14")), None);
}
