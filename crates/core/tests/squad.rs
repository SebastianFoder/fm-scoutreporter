//! Port of squad/analysis.test.ts, squad/squad-fields.test.ts and squad/trial.test.ts.

mod common;
use common::fixture;
use scoutreporter_core::parser::csv_parser::parse_players_csv;
use scoutreporter_core::position_slots::PositionSlot;
use scoutreporter_core::squad::analysis::{
    CoachStars, FindingKind, MemberStatus, ProspectBasis, Severity, SquadAnalysisInput, SquadCandidate,
    SquadPlayerInfo, SquadSlotInput, Unavailable, analyse_squad, find_upgrades, pick_eleven,
};
use scoutreporter_core::squad::squad_fields::{
    SquadColumns, StatusTier, is_injured, is_on_loan, is_picked_to_start, parse_squad_fields, parse_time_missed,
    status_tier,
};
use scoutreporter_core::squad::trial::compare_trial;
use std::collections::{HashMap, HashSet};

fn c(id: &str, score: f64) -> SquadCandidate {
    SquadCandidate::new(id, score, None)
}
fn cp(id: &str, score: f64, potential: f64) -> SquadCandidate {
    SquadCandidate::new(id, score, Some(potential))
}
fn slot(key: &str, candidates: &[SquadCandidate]) -> SquadSlotInput {
    SquadSlotInput { key: key.into(), candidates: candidates.to_vec() }
}
fn player(id: &str, age: u16) -> SquadPlayerInfo {
    SquadPlayerInfo { id: id.into(), age, ..Default::default() }
}
fn input(slots: Vec<SquadSlotInput>, players: Vec<SquadPlayerInfo>) -> SquadAnalysisInput {
    SquadAnalysisInput { slots, players, ..Default::default() }
}
fn ids(picks: &[Option<SquadCandidate>]) -> Vec<Option<&str>> {
    picks.iter().map(|p| p.as_ref().map(|p| p.id.as_str())).collect()
}
fn status_map(res: &scoutreporter_core::squad::analysis::SquadAnalysis) -> HashMap<String, MemberStatus> {
    res.rest.iter().map(|m| (m.id.clone(), m.status)).collect()
}

#[test]
fn leaves_a_slot_empty_instead_of_failing_when_nobody_can_play_it() {
    let dc = [c("a", 12.0), c("b", 11.0)];
    let picks = pick_eleven(&[slot("GK", &[]), slot("DC", &dc), slot("DC", &dc)], &HashSet::new());
    assert_eq!(picks[0], None);
    let mut rest: Vec<&str> = picks[1..].iter().map(|p| p.as_ref().unwrap().id.as_str()).collect();
    rest.sort();
    assert_eq!(rest, ["a", "b"]);
}

#[test]
fn second_eleven_only_uses_players_left_out_of_the_first() {
    let slots = [slot("ST", &[c("a", 14.0), c("b", 12.0), c("d", 9.0)]), slot("AMR", &[c("b", 13.0), c("e", 10.0)])];
    let first = pick_eleven(&slots, &HashSet::new());
    assert_eq!(ids(&first), [Some("a"), Some("b")]);
    let second = pick_eleven(&slots, &["a".to_string(), "b".to_string()].into_iter().collect());
    assert_eq!(ids(&second), [Some("d"), Some("e")]);
}

#[test]
fn flags_empty_positions_missing_cover_weak_starters_and_drop_offs() {
    let dc = [c("d1", 14.0), c("d2", 13.5), c("d3", 13.0), c("d4", 11.0)];
    let mut inp = input(
        vec![
            slot("GK", &[c("gk", 13.0)]),
            slot("DL", &[]),
            slot("DC", &dc),
            slot("DC", &dc),
            slot("ST", &[c("s1", 11.0), c("s2", 10.5)]),
        ],
        ["gk", "d1", "d2", "d3", "d4", "s1", "s2"].iter().map(|id| player(id, 25)).collect(),
    );
    inp.goalkeeper_slots = vec![0];
    let res = analyse_squad(&inp);
    let kinds: Vec<String> =
        res.findings.iter().map(|f| format!("{}@{}", f.kind.name(), f.index.unwrap_or(99))).collect();
    assert!(kinds.contains(&"empty@1".to_string()));
    assert!(kinds.contains(&"no-cover@0".to_string()));
    let no_cover = res.findings.iter().find(|f| matches!(f.kind, FindingKind::NoCover { .. })).unwrap();
    assert_eq!(no_cover.severity, Severity::High, "a lone keeper is high priority");
    assert!(kinds.contains(&"weak@4".to_string()), "the striker is the weak link");
    // d4 (11) covers d1 (14): 3 points lower.
    let drop = res.findings.iter().find_map(|f| match &f.kind {
        FindingKind::DropOff { backup, .. } => Some(backup.id.clone()),
        _ => None,
    });
    assert_eq!(drop.as_deref(), Some("d4"));
    assert_eq!(res.findings[0].severity, Severity::High);
    assert_eq!(res.first_xi.filled, 4);
    assert_eq!(res.second_xi.filled, 3);
}

#[test]
fn ageing_starter_names_a_young_successor_when_there_is_one() {
    let res = analyse_squad(&input(
        vec![slot("ST", &[c("old", 14.0), cp("kid", 12.0, 15.0)]), slot("AMC", &[c("x", 14.0), c("y", 13.0)])],
        vec![player("old", 33), player("kid", 19), player("x", 25), player("y", 25)],
    ));
    let ageing = res.findings.iter().find(|f| matches!(f.kind, FindingKind::Ageing { .. })).unwrap();
    let FindingKind::Ageing { successor, .. } = &ageing.kind else { unreachable!() };
    assert_eq!(successor.as_ref().map(|s| s.pick.id.as_str()), Some("kid"));
    assert_eq!(ageing.severity, Severity::Info);
    let prospect = res.findings.iter().find_map(|f| match &f.kind {
        FindingKind::Prospect { prospect, .. } => Some(prospect.pick.id.clone()),
        _ => None,
    });
    assert_eq!(prospect.as_deref(), Some("kid"));
}

#[test]
fn no_prospect_check_when_scores_are_already_at_full_potential() {
    let mut inp =
        input(vec![slot("ST", &[c("a", 14.0), cp("kid", 12.0, 16.0)])], vec![player("a", 25), player("kid", 18)]);
    inp.potential_basis = true;
    let res = analyse_squad(&inp);
    assert!(!res.findings.iter().any(|f| matches!(f.kind, FindingKind::Prospect { .. })));
}

#[test]
fn sorts_the_rest_of_the_squad_into_prospects_young_players_surplus_and_no_fit() {
    let res = analyse_squad(&input(
        vec![slot("ST", &[c("a", 14.0), c("b", 13.0), cp("kid", 10.0, 15.0), c("teen", 9.0), c("vet", 8.0)])],
        vec![
            player("a", 26),
            player("b", 26),
            player("kid", 18),
            player("teen", 17),
            player("vet", 30),
            player("gk", 28),
        ],
    ));
    let status = status_map(&res);
    let expected: HashMap<String, MemberStatus> = [
        ("kid", MemberStatus::Prospect),
        ("teen", MemberStatus::Young),
        ("vet", MemberStatus::Surplus),
        ("gk", MemberStatus::NoFit),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    assert_eq!(status, expected);
    assert_eq!(res.rest.iter().find(|m| m.id == "vet").unwrap().gap, Some(-6.0));
}

#[test]
fn upgrades_beat_the_weakest_starter_of_a_position_by_the_margin() {
    let dc = [c("d1", 14.0), c("d2", 12.0)];
    let analysis = analyse_squad(&input(
        vec![slot("DC", &dc), slot("DC", &dc), slot("GK", &[])],
        vec![player("d1", 25), player("d2", 25)],
    ));
    let pool_dc = [c("s1", 12.3), c("s2", 12.6), c("s3", 15.0)];
    let pool = [slot("DC", &pool_dc), slot("DC", &pool_dc), slot("GK", &[c("g1", 9.0)])];
    let ups = find_upgrades(&analysis, &pool, 0.5, 3);
    let dc_up = ups.iter().find(|u| u.key == "DC").unwrap();
    assert_eq!(dc_up.indices, [0, 1]);
    assert_eq!(dc_up.starter.as_ref().map(|s| s.id.as_str()), Some("d2"));
    let names: Vec<&str> = dc_up.candidates.iter().map(|x| x.id.as_str()).collect();
    assert_eq!(names, ["s3", "s2"]);
    // Nobody in the squad plays GK, so any keeper is an upgrade.
    let gk: Vec<&str> = ups.iter().find(|u| u.key == "GK").unwrap().candidates.iter().map(|x| x.id.as_str()).collect();
    assert_eq!(gk, ["g1"]);
}

#[test]
fn unavailable_players_stay_out_of_both_elevens_but_are_listed_with_the_reason() {
    let mut inp = input(
        vec![slot("ST", &[c("a", 15.0), c("b", 13.0), c("d", 12.0), c("e", 11.0)])],
        vec![player("a", 25), player("b", 25), player("d", 25), player("e", 25)],
    );
    inp.unavailable =
        [("a".to_string(), Unavailable::Injured), ("b".to_string(), Unavailable::Loan)].into_iter().collect();
    let res = analyse_squad(&inp);
    assert_eq!(res.slots[0].starter.as_ref().unwrap().id, "d");
    assert_eq!(res.slots[0].backup.as_ref().unwrap().id, "e");
    let status = status_map(&res);
    assert_eq!(status.len(), 2);
    assert_eq!(status["a"], MemberStatus::Injured);
    assert_eq!(status["b"], MemberStatus::Loan);
}

#[test]
fn without_ca_pa_the_coachs_stars_find_prospects() {
    let stars = |ability, potential| Some(CoachStars { ability, potential });
    let res = analyse_squad(&input(
        vec![slot("ST", &[c("star", 14.0), c("kid", 10.0), c("meh", 9.0)])],
        vec![
            SquadPlayerInfo { stars: stars(3.0, 3.0), ..player("star", 27) },
            SquadPlayerInfo { stars: stars(1.5, 4.5), ..player("kid", 18) },
            SquadPlayerInfo { stars: stars(1.5, 3.5), ..player("meh", 18) },
        ],
    ));
    let (prospect, basis) = res
        .findings
        .iter()
        .find_map(|f| match &f.kind {
            FindingKind::Prospect { prospect, basis, .. } => Some((prospect.pick.id.clone(), *basis)),
            _ => None,
        })
        .unwrap();
    assert_eq!(prospect, "kid");
    let ProspectBasis::Stars { potential_stars, .. } = basis else { panic!("{basis:?}") };
    assert_eq!(potential_stars, 4.5);
    // "meh" (3.5 against 3.0) is not a full star above the starter.
    assert_eq!(res.rest.iter().find(|m| m.id == "meh").unwrap().status, MemberStatus::Young);
}

#[test]
fn squad_status_promised_starters_left_out_and_backups_who_start() {
    let pt = |id: &str, s: &str| SquadPlayerInfo { playing_time: Some(s.into()), ..player(id, 25) };
    let res = analyse_squad(&input(
        vec![slot("ST", &[c("fringe", 15.0), c("star", 12.0), c("important", 11.0), c("x", 10.0)])],
        vec![
            pt("fringe", "Fringe Player"),
            pt("star", "Star Player"),
            pt("important", "Important Player"),
            pt("x", "Squad Player"),
        ],
    ));
    let benched: Vec<(String, Option<u8>)> = res
        .findings
        .iter()
        .filter_map(|f| match &f.kind {
            FindingKind::StatusBenched { id, xi, .. } => Some((id.clone(), *xi)),
            _ => None,
        })
        .collect();
    assert_eq!(benched, [("important".to_string(), None), ("star".to_string(), Some(2))]);
    assert!(
        res.findings
            .iter()
            .any(|f| matches!(&f.kind, FindingKind::StatusStarting { starter, .. } if starter.id == "fringe"))
    );
}

#[test]
fn compares_the_first_eleven_with_the_fm_team_sheet() {
    let picked = |id: &str, start: bool| SquadPlayerInfo { picked_to_start: Some(start), ..player(id, 25) };
    let res = analyse_squad(&input(
        vec![slot("ST", &[c("a", 15.0), c("b", 13.0)]), slot("GK", &[c("g", 12.0), c("h", 11.0)])],
        vec![picked("a", false), picked("b", true), picked("g", true), picked("h", false)],
    ));
    let sel = res.selection.unwrap();
    assert_eq!(sel.matching, 1);
    assert_eq!(sel.not_picked, ["a"]);
    assert_eq!(sel.dropped, ["b"]);
    let none = analyse_squad(&input(vec![slot("ST", &[c("a", 15.0)])], vec![player("a", 25)]));
    assert!(none.selection.is_none());
}

#[test]
fn prospects_must_outgrow_what_a_young_starter_will_become_and_are_named_once() {
    let res = analyse_squad(&input(
        vec![
            // The starter is young and projects to 15: a 15.2 prospect is not enough.
            slot("ST", &[cp("youngStar", 13.0, 15.0), cp("kid", 10.0, 15.2)]),
            // Here the starter has peaked at 12: kid (14.6) and teen (14) both outgrow them.
            slot("AMC", &[cp("peaked", 12.0, 12.0), cp("kid", 11.0, 14.6), cp("teen", 10.0, 14.0)]),
            slot("AMR", &[cp("winger", 12.0, 12.0), cp("kid", 11.0, 14.6), cp("teen", 10.5, 14.0)]),
        ],
        vec![
            player("youngStar", 20),
            player("kid", 18),
            player("peaked", 27),
            player("winger", 27),
            player("teen", 17),
        ],
    ));
    let mut prospects: Vec<(usize, String)> = res
        .findings
        .iter()
        .filter_map(|f| match &f.kind {
            FindingKind::Prospect { prospect, .. } => Some((f.index.unwrap(), prospect.pick.id.clone())),
            _ => None,
        })
        .collect();
    prospects.sort();
    // kid is named once (AMC, the bigger margin), teen takes AMR, ST gets none.
    assert_eq!(prospects, [(1, "kid".to_string()), (2, "teen".to_string())]);
}

#[test]
fn a_starter_elsewhere_in_the_eleven_is_never_a_prospect() {
    let res = analyse_squad(&input(
        vec![
            slot("AML", &[cp("a", 14.0, 14.0), cp("b", 12.0, 16.0)]),
            slot("AMC", &[cp("b", 13.0, 16.0), cp("d", 11.0, 11.0)]),
        ],
        vec![player("a", 27), player("b", 19), player("d", 27)],
    ));
    assert_eq!(res.slots[1].starter.as_ref().unwrap().id, "b");
    assert!(
        !res.findings
            .iter()
            .any(|f| matches!(&f.kind, FindingKind::Prospect { prospect, .. } if prospect.pick.id == "b"))
    );
}

#[test]
#[allow(clippy::type_complexity)]
fn pairs_each_change_to_the_fm_team_sheet_by_position() {
    let p = |id: &str, age: u16, start: bool, at: Option<PositionSlot>| SquadPlayerInfo {
        picked_to_start: Some(start),
        picked_at: at,
        ..player(id, age)
    };
    let mut inp = input(
        vec![
            slot("AML", &[c("valan", 13.2), c("ndi", 12.5)]),
            slot("ST", &[c("dutoit", 12.9), c("madsen", 12.7), c("ndi", 11.0)]),
            slot("DM", &[c("jeong", 12.9), c("ristov", 12.8), c("mid", 9.0)]),
        ],
        vec![
            p("valan", 20, false, None),
            p("ndi", 23, true, Some(PositionSlot::AML)),
            p("dutoit", 19, true, Some(PositionSlot::DM)),
            p("madsen", 20, true, Some(PositionSlot::ST)),
            p("jeong", 19, false, None),
            p("ristov", 19, false, None),
            p("mid", 25, false, None),
        ],
    );
    inp.slot_positions = Some(vec![PositionSlot::AML, PositionSlot::ST, PositionSlot::DM]);
    let sel = analyse_squad(&inp).selection.unwrap();
    // Valan replaces Ndi at AML (same position); Jeong comes in at DM for Madsen, the only one left.
    let changes: Vec<(Option<usize>, Option<String>, Option<String>, bool, Option<f64>)> = sel
        .changes
        .iter()
        .map(|ch| {
            (
                ch.index,
                ch.incoming.as_ref().map(|p| p.id.clone()),
                ch.out.as_ref().map(|p| p.id.clone()),
                ch.same_position,
                ch.out.as_ref().and_then(|o| o.score),
            )
        })
        .collect();
    assert_eq!(
        changes,
        [
            (Some(0), Some("valan".into()), Some("ndi".into()), true, Some(12.5)),
            (Some(2), Some("jeong".into()), Some("madsen".into()), false, None),
        ]
    );
    // Du Toit starts in both, but at DM in FM and up front here.
    assert_eq!(sel.moves.len(), 1);
    assert_eq!(
        (sel.moves[0].index, sel.moves[0].id.as_str(), sel.moves[0].from),
        (1, "dutoit", Some(PositionSlot::DM))
    );
}

// squad-fields.test.ts

#[test]
fn reads_the_squad_only_columns_of_a_squad_view_export() {
    let parsed = parse_squad_fields(&fixture("squad.csv"));
    assert_eq!(parsed.by_id.len(), 66);
    assert_eq!(
        parsed.columns,
        SquadColumns {
            picked: true,
            playing_time: true,
            injury: true,
            time_missed: true,
            happiness: true,
            personality: true,
            stars: true
        }
    );
    let keeper = &parsed.by_id["2002083882"]; // Alex Williamson
    assert_eq!(keeper.picked.as_deref(), Some("GK"));
    assert_eq!(keeper.playing_time.as_deref(), Some("Cup Goalkeeper"));
    assert_eq!(keeper.ability_stars, Some(2.5));
    assert_eq!(keeper.potential_stars, Some(4.0));
    assert_eq!(keeper.injury, None);
    assert_eq!(keeper.happiness.as_deref(), Some("Delighted"));
    assert_eq!(keeper.personality.as_deref(), Some("Resolute"));
}

#[test]
fn flags_loans_injuries_and_the_fm_starting_eleven() {
    let parsed = parse_squad_fields(&fixture("squad.csv"));
    let all: Vec<_> = parsed.by_id.values().collect();
    assert_eq!(all.iter().filter(|f| is_on_loan(Some(f))).count(), 4);
    assert_eq!(all.iter().filter(|f| is_injured(Some(f))).count(), 2);
    // Eleven picked at a position; S1, S2... are the bench.
    assert_eq!(all.iter().filter(|f| is_picked_to_start(Some(f))).count(), 11);
}

#[test]
fn the_hidden_squad_view_keeps_the_stars_separate_from_ca_and_pa() {
    let hidden = fixture("squad-hidden.csv");
    let parsed = parse_squad_fields(&hidden);
    assert!(parsed.columns.stars);
    assert_eq!(parsed.by_id["2002083882"].potential_stars, Some(4.0));
    let players = parse_players_csv(&hidden);
    let p = players.iter().find(|p| p.unique_id == "2002083882").unwrap();
    assert_eq!(p.potential_ability, Some(120));
    assert_eq!(p.current_ability, Some(112));
    assert_eq!(p.professionalism, Some(15));
    // The Standard-level Squad view has no CA/PA, and the stars are not read as such.
    assert_eq!(parse_players_csv(&fixture("squad.csv"))[0].potential_ability, None);
}

#[test]
fn a_player_export_without_squad_columns_gives_no_squad_fields() {
    let parsed = parse_squad_fields(&fixture("attribute.csv"));
    assert!(!parsed.by_id.is_empty());
    assert!(!parsed.columns.any());
}

#[test]
fn parses_time_missed_and_groups_squad_statuses() {
    assert_eq!(parse_time_missed(Some("9 days")), Some(9.0));
    assert_eq!(parse_time_missed(Some("3 weeks")), Some(21.0));
    assert_eq!(parse_time_missed(Some("2 months")), Some(60.0));
    assert_eq!(parse_time_missed(Some("-")), None);
    assert_eq!(status_tier(Some("Star Player")), StatusTier::Starter);
    assert_eq!(status_tier(Some("First-Choice Goalkeeper")), StatusTier::Starter);
    assert_eq!(status_tier(Some("Fringe Player")), StatusTier::Backup);
    assert_eq!(status_tier(Some("Breakthrough Prospect")), StatusTier::Prospect);
    assert_eq!(status_tier(Some("Out On Loan")), StatusTier::Other);
}

// trial.test.ts

/// A tiny 3-slot "formation": DR, DC, DC.
fn trial_squad(dr_new: Option<f64>, dc_new: Option<f64>) -> Vec<SquadSlotInput> {
    let mut dr = vec![c("rb1", 12.0), c("rb2", 10.0), c("cb3", 9.0)];
    let mut dc = vec![c("cb1", 14.0), c("cb2", 13.0), c("cb3", 11.0), c("cb4", 10.0)];
    if let Some(s) = dr_new {
        dr.push(c("new", s));
    }
    if let Some(s) = dc_new {
        dc.push(c("new", s));
    }
    vec![slot("DR|r", &dr), slot("DC|c", &dc), slot("DC|c", &dc)]
}

fn trial_players() -> Vec<SquadPlayerInfo> {
    ["rb1", "rb2", "cb1", "cb2", "cb3", "cb4", "new"].iter().map(|id| player(id, 25)).collect()
}

#[test]
fn a_signing_who_starts() {
    let before = analyse_squad(&input(trial_squad(None, None), trial_players()));
    let after = analyse_squad(&input(trial_squad(Some(15.0), None), trial_players()));
    let trial = compare_trial(&before, &after, "new");
    assert_eq!(trial.starts_at, Some(0));
    assert_eq!(trial.covers_at, None);
    let first: Vec<(usize, Option<&str>, Option<&str>)> = trial
        .first_xi
        .iter()
        .map(|x| (x.index, x.before.as_ref().map(|p| p.id.as_str()), x.after.as_ref().map(|p| p.id.as_str())))
        .collect();
    assert_eq!(first, [(0, Some("rb1"), Some("new"))]);
    assert_eq!(trial.dropped, ["rb1"]);
    assert!(trial.first_average.after.unwrap() > trial.first_average.before.unwrap());
    let backup = trial.second_xi.iter().find(|x| x.index == 0).and_then(|x| x.after.as_ref()).map(|p| p.id.as_str());
    assert_eq!(backup, Some("rb1"), "the old starter becomes the backup");
}

#[test]
fn a_signing_who_does_not_start_can_still_be_cover_or_change_nothing() {
    let before = analyse_squad(&input(trial_squad(None, None), trial_players()));
    let backup = compare_trial(&before, &analyse_squad(&input(trial_squad(Some(11.0), None), trial_players())), "new");
    assert_eq!(backup.starts_at, None);
    assert_eq!(backup.covers_at, Some(0));
    assert_eq!(backup.first_xi.len(), 0);

    let none = compare_trial(&before, &analyse_squad(&input(trial_squad(Some(1.0), None), trial_players())), "new");
    assert_eq!(none.starts_at, None);
    assert_eq!(none.covers_at, None);
    assert_eq!(none.first_xi.len() + none.second_xi.len(), 0);
}
