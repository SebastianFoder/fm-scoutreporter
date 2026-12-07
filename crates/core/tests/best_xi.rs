//! Port of best-xi/best-xi.test.ts.

use scoutreporter_core::best_xi::formations::{
    FormationSpot, find_formation, formations, is_valid_formation, spots_for_slots,
};
use scoutreporter_core::best_xi::money::{
    TransferValue, format_money, parse_budget_input, parse_money, parse_transfer_value, parse_weekly_wage,
    transfer_value_sort_key,
};
use scoutreporter_core::best_xi::roles::parse_slot_settings;
use scoutreporter_core::best_xi::solver::{
    InfeasibleReason, XiCandidate, XiOptions, XiResult, XiSlot, solve_best_xi, xi_cost_range,
};
use scoutreporter_core::position_slots::PositionSlot;
use std::collections::{HashMap, HashSet};

fn range(low: f64, high: f64) -> TransferValue {
    TransferValue::Range { low, high }
}

#[test]
fn parses_fm_money_strings() {
    assert_eq!(parse_money("€2.5M"), Some(2_500_000.0));
    assert_eq!(parse_money("€140K"), Some(140_000.0));
    assert_eq!(parse_money("£330"), Some(330.0));
    assert_eq!(parse_money("2,5M"), Some(2_500_000.0));
    assert_eq!(parse_money("2,500,000"), Some(2_500_000.0));
    assert_eq!(parse_money("Not for Sale"), None);
}

#[test]
fn parses_transfer_value_ranges() {
    assert_eq!(parse_transfer_value(Some("€250K - €2.5M")), range(250_000.0, 2_500_000.0));
    assert_eq!(parse_transfer_value(Some("€35K")), range(35_000.0, 35_000.0));
    assert_eq!(parse_transfer_value(None), TransferValue::None);
    assert_eq!(parse_transfer_value(Some("€0")), TransferValue::None);
    assert_eq!(parse_transfer_value(Some("Not for Sale")), TransferValue::Unavailable);
}

#[test]
fn sorts_transfer_values_by_the_middle_of_the_range() {
    assert_eq!(transfer_value_sort_key(Some("€250K - €2.5M")), Some(1_375_000.0));
    assert_eq!(transfer_value_sort_key(Some("£950K")), Some(950_000.0));
    assert_eq!(transfer_value_sort_key(None), None);
    assert_eq!(transfer_value_sort_key(Some("€0")), None);
    assert_eq!(transfer_value_sort_key(Some("Not for Sale")), None);
}

#[test]
fn normalises_wages_to_per_week() {
    assert_eq!(parse_weekly_wage(Some("€1.9K p/w")), Some(1900.0));
    assert_eq!(parse_weekly_wage(Some("€52K p/a")), Some(1000.0));
    assert_eq!(parse_weekly_wage(None), None);
}

#[test]
fn reads_typed_budgets_and_formats_amounts() {
    let b = parse_budget_input("");
    assert_eq!((b.value, b.valid), (None, true));
    let b = parse_budget_input("15m");
    assert_eq!((b.value, b.valid), (Some(15_000_000.0), true));
    let b = parse_budget_input("€750K");
    assert_eq!((b.value, b.valid), (Some(750_000.0), true));
    assert!(!parse_budget_input("lots").valid);
    assert_eq!(format_money(2_500_000.0, "€", None), "€2.5M");
    assert_eq!(format_money(12_400_000.0, "£", None), "£12.4M");
    assert_eq!(format_money(750_000.0, "€", None), "€750K");
    assert_eq!(format_money(330.0, "€", None), "€330");
    assert_eq!(format_money(2_500_000.0, "€", Some("fr-FR")), "€2,5M");
    assert_eq!(format_money(2_500_000.0, "€", Some("en-GB")), "€2.5M");
}

#[test]
fn every_preset_is_a_valid_distinct_fm_formation_with_a_pitch_point_per_spot() {
    let list = formations();
    for f in list {
        assert!(is_valid_formation(&f.spots), "{}", f.id);
        assert_eq!(f.slots.len(), 11, "{}", f.id);
        let points: HashSet<String> = f.spots.iter().map(|s| format!("{:?}", s.xy())).collect();
        assert_eq!(points.len(), 11, "{}", f.id);
        assert!(std::ptr::eq(find_formation(&f.spots, list).unwrap(), f), "{} duplicates another preset", f.id);
    }
    let ids: HashSet<&str> = list.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(ids.len(), list.len());
}

#[test]
fn lays_out_settings_saved_before_the_tactics_pitch_on_fm_spots() {
    use FormationSpot as F;
    use PositionSlot::*;
    assert_eq!(
        spots_for_slots(&[GK, DR, DC, DC, DL, DM, DM, AMR, AMC, AML, ST]),
        Some(vec![F::GK, F::DR, F::DCR, F::DCL, F::DL, F::DMCR, F::DMCL, F::AMR, F::AMC, F::AML, F::STC])
    );
    assert_eq!(spots_for_slots(&[GK, DC, DC, DC, DC, MC, MC, MC, AMC, ST, ST]), None);
    let mut legacy: Vec<serde_json::Value> = ["GK", "DR", "DC", "DC", "DL", "MR", "MC", "MC", "ML", "ST", "ST"]
        .iter()
        .map(|s| serde_json::json!({ "slot": s, "role": "auto" }))
        .collect();
    legacy[9]["role"] = "my-profile".into();
    let parsed = parse_slot_settings(&serde_json::Value::Array(legacy)).unwrap();
    let spots: Vec<FormationSpot> = parsed.iter().map(|s| s.spot).collect();
    assert_eq!(find_formation(&spots, formations()).map(|f| f.id.as_str()), Some("4-4-2"));
    assert_eq!(parsed.iter().find(|s| s.role == "my-profile").map(|s| s.slot), Some(ST));
    let all_gk: Vec<serde_json::Value> =
        parsed.iter().map(|s| serde_json::json!({ "spot": "GK", "slot": s.slot, "role": s.role })).collect();
    assert_eq!(parse_slot_settings(&serde_json::Value::Array(all_gk)), None, "two keepers are rejected");
    // Settings round-trip through their stored JSON.
    let json = serde_json::to_value(&parsed).unwrap();
    assert_eq!(parse_slot_settings(&json), Some(parsed));
}

fn c(id: &str, score: f64, cost: f64) -> XiCandidate {
    XiCandidate::new(id, score, cost)
}

fn ok_ids(res: &XiResult) -> Vec<String> {
    match res {
        XiResult::Ok { picks, .. } => picks.iter().map(|p| p.id.clone()).collect(),
        other => panic!("expected a line-up, got {other:?}"),
    }
}

fn opts(min: Option<f64>, max: Option<f64>) -> XiOptions {
    XiOptions { min_budget: min, max_budget: max, ..Default::default() }
}

#[test]
fn picks_the_best_distinct_players_when_there_is_no_budget() {
    let dc = [c("a", 15.0, 10.0), c("b", 14.0, 1.0), c("d", 12.0, 1.0)];
    // "a" is also the best striker, but is worth more at the back.
    let st = [c("a", 13.0, 10.0), c("e", 12.5, 3.0)];
    let slots = [
        XiSlot { key: "DC", candidates: &dc },
        XiSlot { key: "DC", candidates: &dc },
        XiSlot { key: "ST", candidates: &st },
    ];
    let res = solve_best_xi(&slots, &XiOptions::default());
    let XiResult::Ok { optimal, total_score, .. } = &res else { panic!("{res:?}") };
    assert!(*optimal);
    let mut ids = ok_ids(&res);
    ids.sort();
    assert_eq!(ids, ["a", "b", "e"]);
    assert_eq!(*total_score, 41.5);
}

#[test]
fn respects_a_maximum_and_a_minimum_budget() {
    let gk = [c("g1", 14.0, 8.0), c("g2", 12.0, 1.0)];
    let st = [c("s1", 16.0, 9.0), c("s2", 13.0, 2.0), c("s3", 10.0, 0.0)];
    let slots = [XiSlot { key: "GK", candidates: &gk }, XiSlot { key: "ST", candidates: &st }];
    let capped = solve_best_xi(&slots, &opts(None, Some(10.0)));
    // g2 + s1 scores 28 at exactly the limit, ahead of g1 + s2 on 27.
    assert_eq!(ok_ids(&capped), ["g2", "s1"]);
    let XiResult::Ok { total_cost, .. } = capped else { unreachable!() };
    assert_eq!(total_cost, 10.0);
    assert_eq!(ok_ids(&solve_best_xi(&slots, &opts(Some(16.0), None))), ["g1", "s1"]);
    assert_eq!(ok_ids(&solve_best_xi(&slots, &opts(Some(2.0), Some(4.0)))), ["g2", "s2"]);
}

#[test]
fn reports_why_no_line_up_exists() {
    let dc = [c("a", 15.0, 5.0)];
    let none: [XiCandidate; 0] = [];
    let short = solve_best_xi(
        &[
            XiSlot { key: "DC", candidates: &dc },
            XiSlot { key: "DC", candidates: &dc },
            XiSlot { key: "GK", candidates: &none },
        ],
        &XiOptions::default(),
    );
    let XiResult::Infeasible { reason, unfilled } = short else { panic!("{short:?}") };
    assert_eq!(reason, InfeasibleReason::Slots);
    // One of the two centre-back slots, and the keeper.
    assert_eq!(unfilled.len(), 2);
    assert!(unfilled.contains(&2));
    let slots = [XiSlot { key: "DC", candidates: &dc }];
    assert_eq!(
        solve_best_xi(&slots, &opts(None, Some(4.0))),
        XiResult::Infeasible { reason: InfeasibleReason::Budget, unfilled: vec![] }
    );
    assert_eq!(xi_cost_range(&slots), Some((5.0, 5.0)));
}

/// Exhaustive search, for checking the solver on small instances.
#[allow(clippy::too_many_arguments)]
fn brute_force(slots: &[XiSlot], min: f64, max: f64) -> Option<f64> {
    fn go(
        slots: &[XiSlot],
        i: usize,
        score: f64,
        cost: f64,
        used: &mut Vec<String>,
        min: f64,
        max: f64,
        best: &mut Option<f64>,
    ) {
        if i == slots.len() {
            if cost >= min && cost <= max && best.is_none_or(|b| score > b) {
                *best = Some(score);
            }
            return;
        }
        for cand in slots[i].candidates {
            if used.contains(&cand.id) {
                continue;
            }
            used.push(cand.id.clone());
            go(slots, i + 1, score + cand.score, cost + cand.cost, used, min, max, best);
            used.pop();
        }
    }
    let mut best = None;
    go(slots, 0, 0.0, 0.0, &mut Vec::new(), min, max, &mut best);
    best
}

/// The TypeScript tests' linear congruential generator, with JavaScript's arithmetic: the product is a
/// double (rounded past 2^53) and `&` takes it modulo 2^32, so the sequence is the TypeScript one.
struct Lcg(f64);
impl Lcg {
    fn next(&mut self) -> f64 {
        let x = (self.0 * 1103515245.0 + 12345.0).trunc() % 4294967296.0;
        let x = if x < 0.0 { x + 4294967296.0 } else { x };
        self.0 = ((x as u64) & 0x7fffffff) as f64;
        self.0 / 0x7fffffff as f64
    }
}

fn js_round(x: f64) -> f64 {
    scoutreporter_core::util::js_round(x)
}

#[test]
fn matches_exhaustive_search_on_random_squads() {
    let mut rng = Lcg(12345.0);
    let layout = ["GK", "DC", "DC", "MC", "MC", "ST"];
    let keys = ["GK", "DC", "MC", "ST"];

    for round in 0..300 {
        struct P {
            id: String,
            cost: f64,
            scores: Vec<(&'static str, f64)>,
        }
        let players: Vec<P> = (0..12)
            .map(|i| {
                let cost = if rng.next() < 0.2 { 0.0 } else { js_round(rng.next() * 50.0) * 100_000.0 };
                // Each player can play one or two positions, with a score per position.
                let mut scores = Vec::new();
                for k in keys {
                    if rng.next() < 0.45 {
                        scores.push((k, 8.0 + js_round(rng.next() * 80.0) / 10.0));
                    }
                }
                P { id: format!("p{i}"), cost, scores }
            })
            .collect();
        let candidates: HashMap<&str, Vec<XiCandidate>> = keys
            .iter()
            .map(|k| {
                let list = players
                    .iter()
                    .filter_map(|p| p.scores.iter().find(|(key, _)| key == k).map(|&(_, s)| c(&p.id, s, p.cost)))
                    .collect();
                (*k, list)
            })
            .collect();
        let slots: Vec<XiSlot> = layout.iter().map(|k| XiSlot { key: k, candidates: &candidates[k] }).collect();

        let mode = round % 4;
        let max = if mode == 0 || mode == 2 { 2_000_000.0 + rng.next() * 12_000_000.0 } else { f64::INFINITY };
        let min = if mode == 1 {
            rng.next() * 14_000_000.0
        } else if mode == 2 {
            max * rng.next()
        } else {
            0.0
        };

        let expected = brute_force(&slots, min, max);
        let res = solve_best_xi(&slots, &opts(Some(min), Some(max)));
        let Some(expected) = expected else {
            assert!(!res.is_ok(), "round {round}");
            continue;
        };
        let XiResult::Ok { picks, total_score, .. } = &res else { panic!("round {round}: {res:?}") };
        assert!((total_score - expected).abs() < 1e-6, "round {round}: {total_score} vs {expected}");
        let distinct: HashSet<&str> = picks.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(distinct.len(), layout.len(), "round {round}");
        let cost: f64 = picks.iter().map(|p| p.cost).sum();
        assert!(cost <= max + 1e-6 && cost >= min - 1e-6, "round {round}");
        for (i, p) in picks.iter().enumerate() {
            assert!(slots[i].candidates.iter().any(|x| x.id == p.id));
        }
    }
}

#[test]
fn solves_a_full_eleven_from_a_large_pool_quickly() {
    let mut rng = Lcg(99.0);
    let layout: Vec<&str> = formations()[0].slots.iter().map(|s| s.as_str()).collect();
    let mut keys: Vec<&str> = Vec::new();
    for k in &layout {
        if !keys.contains(k) {
            keys.push(k);
        }
    }
    let mut pool: HashMap<&str, Vec<XiCandidate>> = keys.iter().map(|k| (*k, Vec::new())).collect();
    for i in 0..4000 {
        let quality = rng.next();
        let cost = js_round(quality.powi(3) * 400.0 * (0.5 + rng.next())) * 100_000.0;
        for k in &keys {
            if rng.next() < 0.2 {
                let score = 8.0 + quality * 8.0 + rng.next() * 2.0;
                pool.get_mut(k).unwrap().push(c(&format!("p{i}"), score, cost));
            }
        }
    }
    let slots: Vec<XiSlot> = layout.iter().map(|k| XiSlot { key: k, candidates: &pool[k] }).collect();
    let started = std::time::Instant::now();
    for o in [opts(None, Some(30_000_000.0)), opts(Some(20_000_000.0), Some(25_000_000.0)), XiOptions::default()] {
        let res = solve_best_xi(&slots, &o);
        let XiResult::Ok { optimal, .. } = res else { panic!("{res:?}") };
        assert!(optimal);
    }
    assert!(started.elapsed().as_millis() < 5000, "took {:?}", started.elapsed());
}

#[test]
fn parses_transfer_value_and_wage_formats_from_other_exports_and_locales() {
    assert_eq!(parse_transfer_value(Some("€1.2M - €3.4M")), range(1_200_000.0, 3_400_000.0));
    assert_eq!(parse_transfer_value(Some("£500K - £1M")), range(500_000.0, 1_000_000.0));
    assert_eq!(parse_transfer_value(Some("€1,2M - €3,4M")), range(1_200_000.0, 3_400_000.0));
    assert_eq!(parse_transfer_value(Some("€1.2M \u{2013} €3.4M")), range(1_200_000.0, 3_400_000.0));
    assert_eq!(parse_transfer_value(Some("€1.2M-€3.4M")), range(1_200_000.0, 3_400_000.0));
    assert_eq!(parse_transfer_value(Some("€1.2M\u{2013}€3.4M")), range(1_200_000.0, 3_400_000.0));
    assert_eq!(parse_transfer_value(Some("€0 - €75K")), range(0.0, 75_000.0));
    assert_eq!(parse_weekly_wage(Some("€1,9K p/w")), Some(1900.0));
    assert_eq!(parse_weekly_wage(Some("€14,25K p/w")), Some(14_250.0));
    assert_eq!(parse_weekly_wage(Some("£12,500 p/w")), Some(12_500.0));
    assert_eq!(parse_weekly_wage(Some("€1.250 p/w")), Some(1250.0));
    assert_eq!(parse_weekly_wage(Some("$2.5k p/w")), Some(2500.0));
}

#[test]
fn lcg_matches_javascript() {
    let mut rng = Lcg(12345.0);
    let got: Vec<f64> = (0..3).map(|_| rng.next()).collect();
    assert_eq!(got, [0.6551540487702722, 0.30481433882602227, 0.6324834826553629]);
}
