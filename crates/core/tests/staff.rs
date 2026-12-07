//! Port of staff/staff.test.ts and staff/backroom.test.ts.

mod common;
use common::fixture;
use scoutreporter_core::staff::backroom::{
    BackroomCounts, BackroomLock, BackroomOptions, BackroomResult, backroom_candidates, backroom_presets, clean_counts,
    clean_locks, matching_preset, pick_backroom,
};
use scoutreporter_core::staff::staff_attributes::{
    STAFF_ATTRIBUTES, StaffAttributeKey as K, band_for_value, parse_staff_rating,
};
use scoutreporter_core::staff::staff_parser::{StaffMember, is_free_agent, parse_staff_csv};
use scoutreporter_core::staff::staff_roles::{
    STAFF_ROLES, roles_for_job, score_staff, score_staff_role, staff_role_by_id, weighted_attributes,
};
use serde_json::json;
use std::collections::HashSet;

fn staff() -> Vec<StaffMember> {
    parse_staff_csv(&fixture("staff.csv")).staff
}

fn counts(pairs: &[(&str, u32)]) -> BackroomCounts {
    pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

#[test]
fn parse_staff_rating_maps_fm26_words_to_their_ranges() {
    assert_eq!(parse_staff_rating(Some("Unsuited")).unwrap().band.max, 3);
    assert_eq!(parse_staff_rating(Some("Competent")).unwrap().band.min, 7);
    assert_eq!(parse_staff_rating(Some("Average")).unwrap().value, 10.5);
    assert_eq!(parse_staff_rating(Some("very good")).unwrap().band.word, "Very Good");
    assert_eq!(parse_staff_rating(Some("Elite")).unwrap().value, 20.0);
    assert_eq!(parse_staff_rating(Some("")), None);
    assert_eq!(parse_staff_rating(Some("-")), None);
}

#[test]
fn parse_staff_rating_accepts_numbers_from_older_exports() {
    let r = parse_staff_rating(Some("15")).unwrap();
    assert_eq!(r.value, 15.0);
    assert!(r.exact);
    assert_eq!(r.band.word, "Very Good");
    assert_eq!(parse_staff_rating(Some("0")), None);
    assert_eq!(parse_staff_rating(Some("21")), None);
    assert_eq!(band_for_value(11.0).word, "Average");
    assert_eq!(band_for_value(12.0).word, "Good");
}

#[test]
fn parse_staff_csv_reads_the_staff_view_export_and_drops_duplicate_people() {
    let res = parse_staff_csv(&fixture("staff.csv"));
    assert!(res.is_staff_export);
    assert_eq!(res.columns.len(), STAFF_ATTRIBUTES.len());
    assert_eq!(res.staff.len(), 398);
    assert_eq!(res.duplicates, 120);

    let first = &res.staff[0];
    assert_eq!(first.name, "Igor Aase");
    assert_eq!(first.preferred_job, "Coach");
    assert_eq!(first.unique_id, "53055066");
    assert_eq!(first.status, "FrA");
    assert_eq!(first.personality, "Fairly Professional");
    assert!(first.eu_national);
    assert_eq!(first.attributes[K::JudgingStaffAbility].unwrap().band.word, "Unsuited");
    assert_eq!(first.attributes[K::JudgingPotentialAbility].unwrap().band.word, "Very Good");
    assert_eq!(first.attributes[K::WorkingWithYoungsters].unwrap().band.word, "Very Good");
    assert!(is_free_agent(first));

    let at_club = res.staff.iter().find(|s| s.name == "Tobias Ackerman").unwrap();
    assert_eq!(at_club.club, "Falkenbergs FF");
    assert_eq!(at_club.status, "");
    assert!(!is_free_agent(at_club));
}

#[test]
fn parse_staff_csv_rejects_a_player_export() {
    assert!(!parse_staff_csv(&fixture("attribute.csv")).is_staff_export);
}

fn shorts(job: &str) -> Vec<&'static str> {
    roles_for_job(job).iter().map(|r| r.short).collect()
}

#[test]
fn roles_for_job_maps_fm_preferred_jobs_to_fm_scoring_roles() {
    assert_eq!(shorts("Goalkeeping Coach"), ["GKC"]);
    assert_eq!(shorts("Head of Youth Development"), ["HoYD"]);
    assert_eq!(shorts("Technical Director"), ["DoF"]);
    assert_eq!(roles_for_job("Coach").len(), 6);
    assert!(roles_for_job("General Manager").is_empty());
    assert!(roles_for_job("Loan Manager").is_empty());
}

#[test]
fn weighted_attributes_lists_a_jobs_relevant_attributes() {
    let mut scout: Vec<&str> = weighted_attributes(&roles_for_job("Scout")).keys().map(|k| k.as_str()).collect();
    scout.sort();
    assert_eq!(scout, ["determination", "judgingCurrentAbility", "judgingPotentialAbility", "tacticalKnowledge"]);
    let coach = weighted_attributes(&roles_for_job("Coach"));
    assert_eq!(coach.get(&K::Attacking), Some(&4.0));
    assert_eq!(coach.get(&K::WorkingWithYoungsters), Some(&1.0));
    assert!(!coach.contains_key(&K::Goalkeeping));
    assert!(!coach.contains_key(&K::JudgingCurrentAbility));
}

#[test]
fn fm_scoring_gives_adaptability_judging_staff_ability_and_negotiating_no_weight() {
    let all: Vec<_> = STAFF_ROLES.iter().collect();
    let used = weighted_attributes(&all);
    for k in [K::Adaptability, K::JudgingStaffAbility, K::Negotiating] {
        assert!(!used.contains_key(&k));
    }
    assert_eq!(STAFF_ROLES.len(), 17);
}

#[test]
fn every_role_weights_only_known_attributes_once() {
    for role in &STAFF_ROLES {
        let keys: HashSet<K> = role.weights.iter().map(|(k, _)| *k).collect();
        assert_eq!(keys.len(), role.weights.len(), "{}", role.id);
    }
}

#[test]
fn score_staff_ranks_a_goalkeeping_specialist_as_a_goalkeeping_coach() {
    let staff = staff();
    let achterberg = staff.iter().find(|s| s.name == "John Achterberg").unwrap();
    let scores = score_staff(achterberg);
    assert_eq!(scores.preferred.unwrap().role.id, "coach-goalkeeping");
    // GK Outstanding x4, Mot Outstanding x3, Auth Very Good x2, Det Outstanding x2, Mgm Very Good x2,
    // Pos Good x2, Yng Very Good x1.
    let expected = (18.5 * 4.0 + 18.5 * 3.0 + 16.0 * 2.0 + 18.5 * 2.0 + 16.0 * 2.0 + 13.0 * 2.0 + 16.0) / 16.0;
    assert!((scores.preferred.unwrap().score - expected).abs() < 1e-9);
    assert_eq!(scores.best.unwrap().role.id, "coach-goalkeeping");
}

#[test]
fn score_staff_role_ignores_unknown_attributes_and_reports_coverage() {
    let staff = parse_staff_csv("Person,UID,GK,Det\nA Keeper,1,Elite,Good\n").staff;
    let r = score_staff_role(&staff[0], staff_role_by_id("coach-goalkeeping").unwrap()).unwrap();
    assert_eq!(r.score, (20.0 * 4.0 + 13.0 * 2.0) / 6.0);
    assert_eq!(r.coverage, 6.0 / 16.0);
    assert_eq!(score_staff_role(&staff[0], staff_role_by_id("physio").unwrap()).unwrap().coverage, 2.0 / 12.0);
}

#[test]
fn head_of_youth_development_potential_and_youngsters_outweigh_judging_ability() {
    let hoyd = staff_role_by_id("head-of-youth").unwrap();
    assert_eq!(hoyd.weight(K::JudgingPotentialAbility), Some(4.0));
    assert_eq!(hoyd.weight(K::WorkingWithYoungsters), Some(4.0));
    assert_eq!(hoyd.weight(K::JudgingCurrentAbility), Some(2.0));
    let staff = parse_staff_csv(
        "Person,UID,JCA,JPA,Yng\nAbility Judge,1,Outstanding,Competent,Competent\nYouth Developer,2,Competent,Outstanding,Outstanding\n",
    )
    .staff;
    let judge = score_staff_role(&staff[0], hoyd).unwrap().score;
    let developer = score_staff_role(&staff[1], hoyd).unwrap().score;
    assert!(developer > judge, "{developer} > {judge}");
}

// backroom.test.ts

fn full() -> &'static BackroomCounts {
    &backroom_presets().iter().find(|p| p.id == "full").unwrap().counts
}

#[test]
fn pick_backroom_fills_the_full_backroom_with_distinct_staff() {
    let staff = staff();
    let BackroomResult::Ok { picks, total_score } = pick_backroom(&staff, full(), &BackroomOptions::default()) else {
        panic!()
    };
    let wanted: u32 = full().values().sum();
    assert_eq!(picks.len(), wanted as usize);
    let ids: HashSet<&str> = picks.iter().map(|p| p.member.unique_id.as_str()).collect();
    assert_eq!(ids.len(), wanted as usize);
    assert!((total_score - picks.iter().map(|p| p.score).sum::<f64>()).abs() < 1e-6);
}

#[test]
fn pick_backroom_beats_a_greedy_role_by_role_pick() {
    let staff = staff();
    let BackroomResult::Ok { total_score, .. } = pick_backroom(&staff, full(), &BackroomOptions::default()) else {
        panic!()
    };
    let mut used: HashSet<String> = HashSet::new();
    let mut greedy = 0.0;
    for (id, n) in full() {
        let mut cands = backroom_candidates(&staff, staff_role_by_id(id).unwrap(), &BackroomOptions::default());
        cands.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
        let picked: Vec<_> = cands.iter().filter(|c| !used.contains(&c.member.unique_id)).take(*n as usize).collect();
        for c in picked {
            used.insert(c.member.unique_id.clone());
            greedy += c.score;
        }
    }
    assert!(total_score >= greedy - 1e-9);
}

#[test]
fn pick_backroom_moves_a_two_role_specialist_to_where_they_add_most() {
    let header = "Person,UID,GK,Phy,SpS,Mot,Auth,Det,Mgm,Pos,Yng";
    let mentals = "Average,Average,Average,Average,Average,Average";
    let csv = [
        header.to_string(),
        format!("A,1,Elite,Elite,Average,{mentals}"),
        format!("B,2,Very Good,Unsuited,Average,{mentals}"),
    ]
    .join("\n");
    let staff = parse_staff_csv(&csv).staff;
    let BackroomResult::Ok { picks, .. } =
        pick_backroom(&staff, &counts(&[("coach-goalkeeping", 1), ("physio", 1)]), &BackroomOptions::default())
    else {
        panic!()
    };
    let who: Vec<(&str, &str)> = picks.iter().map(|p| (p.role.id, p.member.name.as_str())).collect();
    assert!(who.contains(&("coach-goalkeeping", "B")));
    assert!(who.contains(&("physio", "A")));
    assert_eq!(who.len(), 2);
}

#[test]
fn pick_backroom_reports_roles_it_cannot_fill() {
    let staff = staff();
    let res = pick_backroom(
        &staff,
        &counts(&[("physio", 5)]),
        &BackroomOptions { preferred_job_only: true, ..Default::default() },
    );
    let BackroomResult::Short { roles } = res else { panic!("{res:?}") };
    assert_eq!(roles[0].role.id, "physio");
    assert_eq!(roles[0].wanted, 5);
    assert_eq!(roles[0].eligible, 1); // one physio in the fixture (listed twice)
}

#[test]
fn pick_backroom_respects_exclusions_and_the_free_agent_filter() {
    let staff = staff();
    let BackroomResult::Ok { picks, .. } = pick_backroom(&staff, &counts(&[("scout", 1)]), &BackroomOptions::default())
    else {
        panic!()
    };
    let top = picks[0].member.unique_id.clone();
    let again = pick_backroom(
        &staff,
        &counts(&[("scout", 1)]),
        &BackroomOptions { excluded: vec![top.clone()], ..Default::default() },
    );
    assert!(matches!(&again, BackroomResult::Ok { picks, .. } if picks[0].member.unique_id != top));

    let free = pick_backroom(&staff, full(), &BackroomOptions { free_agents_only: true, ..Default::default() });
    assert!(matches!(&free, BackroomResult::Ok { picks, .. } if picks.iter().all(|p| p.member.club.is_empty())));
}

#[test]
fn pick_backroom_with_nothing_wanted_is_empty() {
    assert_eq!(pick_backroom(&staff(), &BackroomCounts::new(), &BackroomOptions::default()), BackroomResult::Empty);
}

#[test]
fn clean_counts_and_matching_preset() {
    let cleaned =
        clean_counts(&json!({ "scout": 3.4, "physio": 0, "nope": 2, "physio2": "x", "sports-scientist": 99 }));
    assert_eq!(cleaned, counts(&[("scout", 3), ("sports-scientist", 10)]));
    assert_eq!(matching_preset(full()).map(|p| p.id), Some("full"));
    let mut more = full().clone();
    more.insert("scout".into(), 9);
    assert_eq!(matching_preset(&more), None);
}

#[test]
fn pick_backroom_keeps_locked_staff_and_re_picks_the_rest_around_them() {
    let staff = staff();
    let wanted = counts(&[("scout", 2), ("physio", 1)]);
    let BackroomResult::Ok { picks, .. } = pick_backroom(&staff, &wanted, &BackroomOptions::default()) else {
        panic!()
    };
    let scouts: Vec<String> =
        picks.iter().filter(|p| p.role.id == "scout").map(|p| p.member.unique_id.clone()).collect();
    let (a, b) = (scouts[0].clone(), scouts[1].clone());

    // Lock the second scout, drop the first: the locked one stays, a new scout fills the other slot.
    let opts = BackroomOptions {
        locked: vec![BackroomLock { role: "scout".into(), id: b.clone() }],
        excluded: vec![a.clone()],
        ..Default::default()
    };
    let BackroomResult::Ok { picks, total_score } = pick_backroom(&staff, &wanted, &opts) else { panic!() };
    let scouts: Vec<_> = picks.iter().filter(|p| p.role.id == "scout").collect();
    assert_eq!(scouts.len(), 2);
    assert!(scouts.iter().any(|p| p.member.unique_id == b && p.locked));
    assert!(scouts.iter().all(|p| p.member.unique_id != a));
    assert_eq!(picks.len(), 3);
    assert!((total_score - picks.iter().map(|p| p.score).sum::<f64>()).abs() < 1e-6);
}

#[test]
fn locked_staff_ignore_the_filters_and_can_fill_every_slot() {
    let staff = staff();
    let signed = staff.iter().find(|m| !m.club.is_empty()).unwrap();
    let opts = BackroomOptions {
        free_agents_only: true,
        locked: vec![BackroomLock { role: "scout".into(), id: signed.unique_id.clone() }],
        ..Default::default()
    };
    let res = pick_backroom(&staff, &counts(&[("scout", 1)]), &opts);
    let BackroomResult::Ok { picks, .. } = res else { panic!() };
    assert_eq!(picks.len(), 1);
    assert!(std::ptr::eq(picks[0].member, signed) && picks[0].locked);
}

#[test]
fn clean_locks_drops_bad_duplicate_and_surplus_locks() {
    let raw = json!([
        { "role": "scout", "id": "a" },
        { "role": "scout", "id": "b" },
        { "role": "scout", "id": "c" },
        { "role": "physio", "id": "a" },
        { "role": "physio" },
        "x",
        { "role": "sports-scientist", "id": "d" },
    ]);
    let locks = clean_locks(&raw, &counts(&[("scout", 2), ("physio", 1)]));
    assert_eq!(
        locks,
        [BackroomLock { role: "scout".into(), id: "a".into() }, BackroomLock { role: "scout".into(), id: "b".into() }]
    );
    assert!(clean_locks(&json!("nope"), &counts(&[("scout", 1)])).is_empty());
}

#[test]
fn staff_members_round_trip_through_their_stored_json() {
    let staff = staff();
    let json = serde_json::to_value(&staff[0]).unwrap();
    assert_eq!(json["uniqueId"], "53055066");
    assert_eq!(json["attributes"]["judgingStaffAbility"]["band"]["word"], "Unsuited");
    assert_eq!(json["attributes"]["judgingStaffAbility"]["value"], 2);
    let back: StaffMember = serde_json::from_value(json).unwrap();
    assert_eq!(back, staff[0]);
}
