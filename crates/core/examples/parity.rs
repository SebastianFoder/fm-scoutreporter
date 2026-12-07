//! Core parity, Rust side: runs crates/core on every fixture in packages/core/fixtures and writes the
//! same JSON document as scripts/parity/ts.ts does from packages/core. scripts/parity/compare.ts diffs
//! the two (`bun run parity` does all three steps).
//!
//!     cargo run --release -p scoutreporter-core --example parity -- <out.json>
//!
//! Keep this file and ts.ts in step: same sections, same keys, same inputs, same order.

use scoutreporter_core::attributes::AttributeKey;
use scoutreporter_core::best_xi::formations::formations;
use scoutreporter_core::best_xi::money::{
    Valuation, currency_prefix, format_money, parse_budget_input, parse_money, parse_transfer_value,
    parse_weekly_wage, transfer_value_sort_key,
};
use scoutreporter_core::best_xi::roles::{Role, SlotSetting, resolve_role, settings_for};
use scoutreporter_core::best_xi::solver::{InfeasibleReason, XiCandidate, XiOptions, XiResult, XiSlot};
use scoutreporter_core::best_xi::solver::{solve_best_xi, xi_cost_range};
use scoutreporter_core::fm27::benchmarks::{fm27_benchmark_profiles, weighted_average};
use scoutreporter_core::fm27::ca_costs::PositionGroup;
use scoutreporter_core::fm27::development::development_plan;
use scoutreporter_core::fm27::player_scores::fm27_player_scores;
use scoutreporter_core::fm27::potential::{CaModelSet, compute_dataset_potentials};
use scoutreporter_core::grades::grade_for;
use scoutreporter_core::parser::csv_parser::parse_players_csv;
use scoutreporter_core::parser::export_locale::english_export;
use scoutreporter_core::position_slots::{PositionSlot, parse_position_slots};
use scoutreporter_core::scan::convert::{ScanFilter, scan_loaned_out, scan_players, scan_staff};
use scoutreporter_core::scan::growth::{GrowthFilter, GrowthSort, SortDir, compare_scans, filter_growth, sort_growth};
use scoutreporter_core::scan::schema::{ScanFile, parse_scan_file};
use scoutreporter_core::scoring::{compute_score, compute_weighted_average, compute_weighted_average_of};
use scoutreporter_core::scouting::fee::{FeeStatus, fee_amount, fee_status};
use scoutreporter_core::squad::analysis::{
    Finding, FindingKind, ProspectBasis, SquadAnalysis, SquadAnalysisInput, SquadCandidate, SquadPlayerInfo,
    SquadSlotInput, Unavailable, analyse_squad, find_upgrades,
};
use scoutreporter_core::squad::squad_fields::{
    ParsedSquadFields, is_injured, is_on_loan, is_picked_to_start, parse_squad_fields,
};
use scoutreporter_core::staff::backroom::{BackroomOptions, BackroomResult, backroom_presets, pick_backroom};
use scoutreporter_core::staff::staff_parser::{StaffMember, parse_staff_csv};
use scoutreporter_core::staff::staff_roles::{StaffRoleScore, score_staff};
use scoutreporter_core::text::compare_names;
use scoutreporter_core::weights::{AttributeWeights, WeightEmphasis};
use scoutreporter_core::{Player, PlayerAttributes};
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

fn v<T: Serialize>(x: T) -> Value {
    serde_json::to_value(x).expect("serialisable")
}

const XI_FORMATIONS: [&str; 3] = ["4-2-3-1", "4-4-2", "3-5-2"];
const SQUAD_FORMATIONS: [&str; 2] = ["4-2-3-1", "4-3-3"];
const BUDGETS: [(&str, Option<f64>, Option<f64>); 5] = [
    ("none", None, None),
    ("max20m", None, Some(20_000_000.0)),
    ("max3m", None, Some(3_000_000.0)),
    ("min5m-max40m", Some(5_000_000.0), Some(40_000_000.0)),
    ("max1", None, Some(1.0)),
];

const MONEY_TEXTS: [&str; 25] = [
    "",
    " ",
    "€0",
    "€2.5M",
    "€750K",
    "£1.2B",
    "$300",
    "€1,500",
    "€1.500.000",
    "2,500,000",
    "15M",
    "750k",
    "abc",
    "€250K - €2.5M",
    "€250K\u{2013}€2.5M",
    "€1.9K p/w",
    "€8K p/m",
    "€100K p/a",
    "Not for Sale",
    "N/A",
    "€-5K",
    "12.5m",
    "1 000 000",
    "€ 3.4M",
    "3.4M €",
];
const MONEY_AMOUNTS: [f64; 14] = [
    0.0,
    1.0,
    99.5,
    999.0,
    1000.0,
    1500.0,
    12_345.0,
    99_999.0,
    250_000.0,
    2_500_000.0,
    12_340_000.0,
    1.5e9,
    -2_500_000.0,
    -750.0,
];
const MONEY_LOCALES: [Option<&str>; 14] = [
    None,
    Some("en"),
    Some("en-GB"),
    Some("fr"),
    Some("de"),
    Some("es"),
    Some("es-419"),
    Some("nb"),
    Some("sv"),
    Some("ar"),
    Some("ja"),
    Some("zh"),
    Some("ru"),
    Some("pt"),
];
const POSITIONS: [&str; 14] = [
    "GK",
    "D (C)",
    "D (RLC)",
    "D/WB (R)",
    "D/WB/M (L)",
    "DM",
    "M (C)",
    "M/AM (RLC)",
    "AM (C), ST (C)",
    "AM (RL), ST (C)",
    "ST (C)",
    "",
    "WB (L)",
    "D (C), DM, M (C)",
];

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/core/fixtures")
}

fn list_csv(dir: &Path, root: &Path, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).expect("fixtures") {
        let p = entry.expect("entry").path();
        if p.is_dir() {
            list_csv(&p, root, out);
        } else if p.extension().is_some_and(|e| e == "csv") {
            let rel = p.strip_prefix(root).expect("relative").to_string_lossy().replace('\\', "/");
            out.push(rel);
        }
    }
}

fn stable_order<T>(xs: &[T], cmp: impl Fn(&T, &T) -> std::cmp::Ordering) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..xs.len()).collect();
    idx.sort_by(|&a, &b| cmp(&xs[a], &xs[b]));
    idx
}

/// The profiles scored on: the FM27 ones and a fixed custom one (same as ts.ts).
fn profiles() -> Vec<(String, AttributeWeights)> {
    let mut out: Vec<(String, AttributeWeights)> =
        fm27_benchmark_profiles().into_iter().map(|p| (p.id, p.weights)).collect();
    use AttributeKey::*;
    out.push((
        "custom".into(),
        AttributeWeights::from_pairs(&[
            (Finishing, 5.0),
            (Composure, 4.0),
            (Pace, 3.0),
            (Acceleration, 3.0),
            (FirstTouch, 2.0),
            (Decisions, 2.0),
            (Strength, 1.0),
            (Reflexes, 1.0),
            (TeamWork, 0.0),
        ]),
    ));
    out
}

fn ca_models(models: &CaModelSet) -> Value {
    let mut by_group = Map::new();
    for g in PositionGroup::ALL {
        by_group.insert(v(g).as_str().expect("group name").to_string(), v(models.by_group(g)));
    }
    json!({ "global": models.global, "byGroup": by_group })
}

fn group(rows: Vec<PlayerAttributes>) -> (CaModelSet, bool, Vec<Player>) {
    let potentials = compute_dataset_potentials(&rows);
    let players: Vec<Player> = {
        let by_id = potentials.by_id(&rows);
        rows.iter().map(|r| Player { raw: r.clone(), potential: by_id.get(r.unique_id.as_str()).map(|p| (*p).clone()) }).collect()
    };
    (potentials.models, potentials.available, players)
}

fn fee_json(f: FeeStatus) -> Value {
    v(f)
}

fn player_report(p: &Player, profiles: &[(String, AttributeWeights)]) -> Value {
    let s = fm27_player_scores(p);
    let plan = development_plan(p);
    let mut weighted = Map::new();
    for (id, weights) in profiles {
        for e in [WeightEmphasis::Linear, WeightEmphasis::Squared] {
            weighted.insert(
                format!("{id}/{}", e.exponent()),
                json!({
                    "average": compute_weighted_average(p, weights, e),
                    "score": compute_score(p, weights, e),
                    "potential": p.potential.as_ref().map(|pp| compute_weighted_average_of(&pp.attributes, weights, e)),
                }),
            );
        }
    }
    let fee = fee_status(&p.raw);
    let tv = p.raw.transfer_value_range.as_deref();
    json!({
        "id": p.raw.unique_id,
        "potential": p.potential,
        "fm27": {
            "roles": s.roles(),
            "best": s.best,
            "vsAge": s.vs_age,
            "bestPotential": s.best_potential,
            "potentialVsPrime": s.potential_vs_prime,
        },
        "grade": grade_for(s.best.score).grade,
        "potentialGrade": s.best_potential.map(|b| grade_for(b.score).grade),
        "weighted": weighted,
        "development": {
            "role": plan.role,
            "isGoalkeeper": plan.is_goalkeeper,
            "endAge": plan.end_age,
            "seasonsLeft": plan.seasons_left,
            "caGap": plan.ca_gap,
            "focus": {
                "kind": plan.focus.kind,
                "attribute": plan.focus.attribute,
                "name": plan.focus.name,
                "reason": plan.focus.reason,
            },
            "trainingRole": {
                "kind": plan.training_role.kind,
                "name": plan.training_role.name,
                "reason": plan.training_role.reason,
            },
            "sessions": plan.sessions,
            "coaching": plan.coaching.iter().map(|c| json!({ "group": c.group.id, "share": c.share })).collect::<Vec<_>>(),
            "items": plan.items,
        },
        "slots": parse_position_slots(&p.raw.position),
        "fee": fee_json(fee),
        "feeAmount": {
            "low": fee_amount(fee, Valuation::Low),
            "mid": fee_amount(fee, Valuation::Mid),
            "high": fee_amount(fee, Valuation::High),
        },
        "transferValue": parse_transfer_value(tv),
        "transferSortKey": transfer_value_sort_key(tv),
        "weeklyWage": parse_weekly_wage(p.raw.wage.as_deref()),
        "currency": currency_prefix(tv).or_else(|| currency_prefix(p.raw.wage.as_deref())),
    })
}

fn roles(settings: &[SlotSetting]) -> Vec<Role> {
    settings.iter().map(|s| resolve_role(s.slot, &s.role, &[])).collect()
}

fn settings_of(id: &str) -> Vec<SlotSetting> {
    settings_for(&formations().iter().find(|f| f.id == id).expect("formation").spots)
}

/// Best XI the way BestXiClient builds it (mid valuation, unknown fees left out under a budget).
fn best_xi(players: &[Player]) -> Value {
    let mut out = Map::new();
    for fid in XI_FORMATIONS {
        let settings = settings_of(fid);
        let rs = roles(&settings);
        for basis in ["current", "potential"] {
            for (bid, min, max) in BUDGETS {
                let budget_active = min.is_some() || max.is_some();
                let mut eligible: Vec<(&Player, HashSet<PositionSlot>, f64)> = Vec::new();
                for p in players {
                    let fee = fee_status(&p.raw);
                    if fee == FeeStatus::NotForSale {
                        continue;
                    }
                    if fee == FeeStatus::Unknown && budget_active {
                        continue;
                    }
                    let at: HashSet<PositionSlot> = parse_position_slots(&p.raw.position).into_iter().collect();
                    eligible.push((p, at, fee_amount(fee, Valuation::Mid).unwrap_or(0.0)));
                }
                let mut groups: Vec<(String, Vec<XiCandidate>)> = Vec::new();
                let mut slot_keys: Vec<String> = Vec::new();
                for (s, role) in settings.iter().zip(&rs) {
                    let key = format!("{}|{}", s.slot.as_str(), role.id);
                    if !groups.iter().any(|(k, _)| *k == key) {
                        let mut candidates = Vec::new();
                        for (p, at, cost) in &eligible {
                            if !at.contains(&s.slot) {
                                continue;
                            }
                            let attrs = if basis == "potential" { p.potential.as_ref().map(|pp| &pp.attributes) } else { None };
                            let score = weighted_average(
                                |k| match attrs {
                                    Some(a) => a[k] as f64,
                                    None => p.raw.attrs[k] as f64,
                                },
                                role.weights.as_slice(),
                                role.emphasis.exponent(),
                            );
                            candidates.push(XiCandidate::new(p.raw.unique_id.clone(), score, *cost));
                        }
                        groups.push((key.clone(), candidates));
                    }
                    slot_keys.push(key);
                }
                let slots: Vec<XiSlot> = slot_keys
                    .iter()
                    .map(|k| XiSlot {
                        key: k,
                        candidates: &groups.iter().find(|(gk, _)| gk == k).expect("group").1,
                    })
                    .collect();
                let opts = XiOptions { min_budget: min, max_budget: max, time_limit_ms: Some(60_000.0), tolerance: None };
                let res = match solve_best_xi(&slots, &opts) {
                    XiResult::Ok { picks, total_score, total_cost, optimal, gap } => json!({
                        "status": "ok",
                        "picks": picks.iter().map(|c| json!({ "id": c.id, "score": c.score, "cost": c.cost })).collect::<Vec<_>>(),
                        "totalScore": total_score,
                        "totalCost": total_cost,
                        "optimal": optimal,
                        "gap": gap,
                    }),
                    XiResult::Infeasible { reason, unfilled } => json!({
                        "status": "infeasible",
                        "reason": if reason == InfeasibleReason::Slots { "slots" } else { "budget" },
                        "unfilled": unfilled,
                        "range": if reason == InfeasibleReason::Budget {
                            xi_cost_range(&slots).map(|(min, max)| json!({ "min": min, "max": max })).unwrap_or(Value::Null)
                        } else {
                            Value::Null
                        },
                    }),
                };
                out.insert(format!("{fid}/{basis}/{bid}"), res);
            }
        }
    }
    Value::Object(out)
}

fn score_slots(players: &[&Player], settings: &[SlotSetting], rs: &[Role], basis: &str) -> Vec<SquadSlotInput> {
    let eligible: Vec<(&Player, HashSet<PositionSlot>)> =
        players.iter().map(|p| (*p, parse_position_slots(&p.raw.position).into_iter().collect())).collect();
    settings
        .iter()
        .zip(rs)
        .map(|(s, role)| {
            let w = role.weights.as_slice();
            let e = role.emphasis.exponent();
            let candidates = eligible
                .iter()
                .filter(|(_, at)| at.contains(&s.slot))
                .map(|(p, _)| {
                    let now = weighted_average(|k| p.raw.attrs[k] as f64, w, e);
                    let potential =
                        p.potential.as_ref().map(|pp| weighted_average(|k| pp.attributes[k] as f64, w, e));
                    let score = match potential {
                        Some(pot) if basis == "potential" => pot,
                        _ => now,
                    };
                    SquadCandidate::new(p.raw.unique_id.clone(), score, potential)
                })
                .collect();
            SquadSlotInput { key: format!("{}|{}", s.slot.as_str(), role.id), candidates }
        })
        .collect()
}

fn finding_json(f: &Finding) -> Value {
    let mut m = Map::new();
    m.insert("severity".into(), v(f.severity));
    m.insert("index".into(), v(f.index));
    m.insert("kind".into(), v(f.kind.name()));
    match &f.kind {
        FindingKind::Empty { count } => {
            m.insert("count".into(), v(count));
        }
        FindingKind::Weak { starter, gap } => {
            m.insert("starter".into(), v(starter));
            m.insert("gap".into(), v(gap));
        }
        FindingKind::NoCover { starter } => {
            m.insert("starter".into(), v(starter));
        }
        FindingKind::DropOff { starter, backup, gap } => {
            m.insert("starter".into(), v(starter));
            m.insert("backup".into(), v(backup));
            m.insert("gap".into(), v(gap));
        }
        FindingKind::Ageing { starter, age, successor } => {
            m.insert("starter".into(), v(starter));
            m.insert("age".into(), v(age));
            m.insert("successor".into(), v(successor));
        }
        FindingKind::Prospect { starter, prospect, basis } => {
            m.insert("starter".into(), v(starter));
            m.insert("prospect".into(), v(prospect));
            let b: &ProspectBasis = basis;
            if let Value::Object(fields) = v(b) {
                m.extend(fields);
            }
        }
        FindingKind::StatusStarting { starter, playing_time } => {
            m.insert("starter".into(), v(starter));
            m.insert("playingTime".into(), v(playing_time));
        }
        FindingKind::StatusBenched { id, playing_time, xi } => {
            m.insert("id".into(), v(id));
            m.insert("playingTime".into(), v(playing_time));
            m.insert("xi".into(), v(xi));
        }
    }
    Value::Object(m)
}

fn analysis_json(a: &SquadAnalysis) -> Value {
    json!({
        "slots": a.slots,
        "firstXi": { "average": a.first_xi.average, "filled": a.first_xi.filled, "averageAge": a.first_xi.average_age },
        "secondXi": { "average": a.second_xi.average, "filled": a.second_xi.filled },
        "findings": a.findings.iter().map(finding_json).collect::<Vec<_>>(),
        "rest": a.rest,
        "selection": a.selection,
    })
}

/// Squad analysis the way SquadClient builds it.
fn squad(players: &[Player], parsed: &ParsedSquadFields, scouts: Option<&[Player]>, has_potential: bool) -> Value {
    let fields = &parsed.by_id;
    let columns = parsed.columns;
    let squad_ids: HashSet<&str> = players.iter().map(|p| p.raw.unique_id.as_str()).collect();
    let pool: Option<Vec<&Player>> =
        scouts.map(|s| s.iter().filter(|p| !squad_ids.contains(p.raw.unique_id.as_str())).collect());
    let squad_players: Vec<&Player> = players.iter().collect();
    let mut out = Map::new();
    for fid in SQUAD_FORMATIONS {
        let settings = settings_of(fid);
        let rs = roles(&settings);
        let bases: &[&str] = if has_potential { &["current", "potential"] } else { &["current"] };
        for &basis in bases {
            for (mode, include_loans, exclude_injured) in [("all", true, false), ("available", false, true)] {
                let mut unavailable: HashMap<String, Unavailable> = HashMap::new();
                if !include_loans {
                    for (id, f) in fields {
                        if is_on_loan(Some(f)) {
                            unavailable.insert(id.clone(), Unavailable::Loan);
                        }
                    }
                }
                if exclude_injured {
                    for (id, f) in fields {
                        if !unavailable.contains_key(id) && is_injured(Some(f)) {
                            unavailable.insert(id.clone(), Unavailable::Injured);
                        }
                    }
                }
                let input = SquadAnalysisInput {
                    slots: score_slots(&squad_players, &settings, &rs, basis),
                    players: players
                        .iter()
                        .map(|p| {
                            let f = fields.get(&p.raw.unique_id);
                            let picked = is_picked_to_start(f);
                            SquadPlayerInfo {
                                id: p.raw.unique_id.clone(),
                                age: p.raw.age,
                                stars: f.and_then(|f| match (f.ability_stars, f.potential_stars) {
                                    (Some(ability), Some(potential)) => {
                                        Some(scoutreporter_core::squad::analysis::CoachStars { ability, potential })
                                    }
                                    _ => None,
                                }),
                                playing_time: f.and_then(|f| f.playing_time.clone()),
                                picked_to_start: if columns.picked { Some(picked) } else { None },
                                picked_at: if picked {
                                    f.and_then(|f| f.picked.as_deref())
                                        .and_then(|s| parse_position_slots(s).first().copied())
                                } else {
                                    None
                                },
                            }
                        })
                        .collect(),
                    goalkeeper_slots: settings
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| s.slot == PositionSlot::GK)
                        .map(|(i, _)| i)
                        .collect(),
                    potential_basis: basis == "potential",
                    unavailable,
                    slot_positions: Some(settings.iter().map(|s| s.slot).collect()),
                };
                let analysis = analyse_squad(&input);
                let upgrades = pool.as_ref().map(|pool| {
                    find_upgrades(&analysis, &score_slots(pool, &settings, &rs, basis), 0.5, 3)
                        .iter()
                        .map(|u| json!({ "key": u.key, "indices": u.indices, "starter": u.starter, "candidates": u.candidates }))
                        .collect::<Vec<_>>()
                });
                out.insert(
                    format!("{fid}/{basis}/{mode}"),
                    json!({ "analysis": analysis_json(&analysis), "upgrades": upgrades }),
                );
            }
        }
    }
    Value::Object(out)
}

fn players_section(rows: Vec<PlayerAttributes>, profiles: &[(String, AttributeWeights)]) -> (Vec<Player>, Map<String, Value>) {
    let rows_json = v(&rows);
    let name_order = stable_order(&rows, |a, b| compare_names(&a.player, &b.player));
    let position_order = stable_order(&rows, |a, b| compare_names(&a.position, &b.position));
    let (models, available, players) = group(rows);
    let mut m = Map::new();
    m.insert("rows".into(), rows_json);
    m.insert("caModels".into(), ca_models(&models));
    m.insert("available".into(), v(available));
    m.insert("players".into(), Value::Array(players.iter().map(|p| player_report(p, profiles)).collect()));
    m.insert("nameOrder".into(), v(name_order));
    m.insert("positionOrder".into(), v(position_order));
    m.insert("bestXi".into(), best_xi(&players));
    (players, m)
}

fn role_score(r: Option<&StaffRoleScore>) -> Value {
    r.map(|r| json!({ "role": r.role.id, "score": r.score, "coverage": r.coverage })).unwrap_or(Value::Null)
}

fn staff_section(staff: &[StaffMember]) -> Map<String, Value> {
    let mut backroom = Map::new();
    let options = [
        ("default", BackroomOptions::default()),
        ("freeAgents", BackroomOptions { free_agents_only: true, ..Default::default() }),
        ("preferredJob", BackroomOptions { preferred_job_only: true, ..Default::default() }),
    ];
    for preset in backroom_presets() {
        for (oid, opts) in &options {
            let r = match pick_backroom(staff, &preset.counts, opts) {
                BackroomResult::Empty => json!({ "kind": "empty" }),
                BackroomResult::Ok { picks, total_score } => json!({
                    "kind": "ok",
                    "totalScore": total_score,
                    "picks": picks.iter().map(|p| json!({
                        "role": p.role.id,
                        "member": p.member.unique_id,
                        "score": p.score,
                        "coverage": p.coverage,
                        "locked": p.locked,
                    })).collect::<Vec<_>>(),
                }),
                BackroomResult::Short { roles } => json!({
                    "kind": "short",
                    "roles": roles.iter().map(|x| json!({ "role": x.role.id, "wanted": x.wanted, "eligible": x.eligible })).collect::<Vec<_>>(),
                }),
            };
            backroom.insert(format!("{}/{oid}", preset.id), r);
        }
    }
    let scores: Vec<Value> = staff
        .iter()
        .map(|s| {
            let sc = score_staff(s);
            json!({
                "id": s.unique_id,
                "all": sc.all.iter().map(|r| role_score(Some(r))).collect::<Vec<_>>(),
                "best": role_score(sc.best.as_ref()),
                "preferred": role_score(sc.preferred.as_ref()),
            })
        })
        .collect();
    let mut m = Map::new();
    m.insert("scores".into(), Value::Array(scores));
    m.insert("nameOrder".into(), v(stable_order(staff, |a, b| compare_names(&a.name, &b.name))));
    m.insert("backroom".into(), Value::Object(backroom));
    m
}

/// Two scans for Growth (same as ts.ts): the sample without every seventh player, and the sample
/// with a few deterministic changes.
fn growth_scans(scan: &ScanFile) -> (ScanFile, ScanFile) {
    let mut older = scan.clone();
    older.players = scan.players.iter().enumerate().filter(|(i, _)| i % 7 != 3).map(|(_, p)| p.clone()).collect();
    let mut newer = scan.clone();
    newer.meta.game_date = Some("2027-10-14".into());
    for (i, p) in newer.players.iter_mut().enumerate() {
        if i % 3 == 0 {
            p.ca += 2;
        }
        if i % 5 == 0 {
            p.pa -= 1;
        }
        if i % 4 == 0 {
            let a = &mut p.attributes;
            if let Some(x) = a.get(AttributeKey::Finishing) {
                a.set(AttributeKey::Finishing, Some((x + 1).min(20)));
            }
            if let Some(x) = a.get(AttributeKey::Pace) {
                a.set(AttributeKey::Pace, Some((x as i32 - 2).max(1) as u8));
            }
            if let Some(x) = a.get(AttributeKey::Decisions) {
                a.set(AttributeKey::Decisions, Some((x + 3).min(20)));
            }
        }
        if i % 6 == 0
            && let Some(age) = p.age.as_mut()
        {
            *age += 1;
        }
    }
    (older, newer)
}

fn scan_section(profiles: &[(String, AttributeWeights)]) -> Value {
    let text = std::fs::read_to_string(fixtures_dir().join("scan-sample.json")).expect("scan sample");
    let scan = parse_scan_file(&text).expect("valid scan");
    let rows = scan_players(&scan.players, &ScanFilter::default());
    let club = scan.meta.my_club.clone().unwrap_or_default();
    let club_rows = scan_players(&scan.players, &ScanFilter { club: Some(club.clone()) });
    let staff = scan_staff(&scan.staff);
    let (_, players_json) = players_section(rows, profiles);

    let (older, newer) = growth_scans(&scan);
    let report = compare_scans(&older, &newer);
    let all: Vec<_> = report.rows.iter().collect();
    let mut order = Map::new();
    let sorts = [
        ("caChange", GrowthSort::CaChange),
        ("attributeChange", GrowthSort::AttributeChange),
        ("paChange", GrowthSort::PaChange),
        ("ca", GrowthSort::Ca),
        ("age", GrowthSort::Age),
        ("name", GrowthSort::Name),
    ];
    for (sid, s) in sorts {
        for (did, d) in [("asc", SortDir::Asc), ("desc", SortDir::Desc)] {
            order.insert(
                format!("{sid}/{did}"),
                v(sort_growth(&all, s, d).iter().map(|r| r.player.uid).collect::<Vec<_>>()),
            );
        }
    }
    let uids = |f: GrowthFilter| v(filter_growth(&report.rows, &f).iter().map(|r| r.player.uid).collect::<Vec<_>>());
    let club_query: String = club.chars().take(5).collect();
    let filters = json!({
        "gain2": uids(GrowthFilter { min_ca_gain: Some(2), ..Default::default() }),
        "age21": uids(GrowthFilter { max_age: Some(21), ..Default::default() }),
        "query": uids(GrowthFilter { query: Some(" an ".into()), ..Default::default() }),
        "club": uids(GrowthFilter { query: Some(club_query), ..Default::default() }),
    });

    let mut staff_json = Map::new();
    staff_json.insert("members".into(), v(&staff));
    staff_json.extend(staff_section(&staff));

    json!({
        "players": players_json,
        "clubRows": club_rows,
        "loanedOut": scan_loaned_out(&scan.players, &club),
        "staff": staff_json,
        "growth": {
            "days": report.days,
            "newPlayers": report.new_players.iter().map(|p| p.uid).collect::<Vec<_>>(),
            "rows": report.rows.iter().map(|r| json!({
                "uid": r.player.uid,
                "caFrom": r.ca_from,
                "caChange": r.ca_change,
                "paChange": r.pa_change,
                "attributeChange": r.attribute_change,
                "changes": r.changes,
                "ageFrom": r.age_from,
            })).collect::<Vec<_>>(),
            "order": order,
            "filters": filters,
        },
    })
}

fn static_section() -> Value {
    let mut grades = Vec::new();
    let mut s = 0.0;
    while s <= 20.0 {
        let g = grade_for(s);
        grades.push(json!([s, g.grade, g.tier]));
        s += 0.25;
    }
    let money: Vec<Value> = MONEY_TEXTS
        .iter()
        .map(|&t| {
            let b = parse_budget_input(t);
            json!({
                "text": t,
                "parseMoney": parse_money(t),
                "transferValue": parse_transfer_value(Some(t)),
                "sortKey": transfer_value_sort_key(Some(t)),
                "weeklyWage": parse_weekly_wage(Some(t)),
                "currency": currency_prefix(Some(t)),
                "budget": { "value": b.value, "valid": b.valid },
            })
        })
        .collect();
    let mut formatted = Vec::new();
    for n in MONEY_AMOUNTS {
        for l in MONEY_LOCALES {
            for prefix in ["€", "£"] {
                formatted.push(json!([n, prefix, l, format_money(n, prefix, l)]));
            }
        }
    }
    json!({
        "money": money,
        "formatMoney": formatted,
        "grades": grades,
        "positionSlots": POSITIONS.iter().map(|p| json!([p, parse_position_slots(p)])).collect::<Vec<_>>(),
    })
}

fn main() {
    let out = std::env::args().nth(1);
    let root = fixtures_dir();
    let mut files = Vec::new();
    list_csv(&root, &root, &mut files);
    files.sort();
    let profiles = profiles();
    let file_name = |f: &str| f.rsplit('/').next().unwrap_or(f).to_string();

    let mut fixtures = Map::new();
    let mut parsed: HashMap<String, Vec<Player>> = HashMap::new();
    // Player imports first: the squad fixtures use their folder's scouting import as the upgrade pool.
    for f in &files {
        if file_name(f).starts_with("staff") {
            continue;
        }
        let csv = std::fs::read_to_string(root.join(f)).expect("fixture");
        let (players, mut m) = players_section(parse_players_csv(&csv), &profiles);
        let mut doc = Map::new();
        doc.insert("english".into(), v(english_export(&csv).split('\n').collect::<Vec<_>>()));
        doc.append(&mut m);
        fixtures.insert(f.clone(), Value::Object(doc));
        parsed.insert(f.clone(), players);
    }
    for f in &files {
        let name = file_name(f);
        let csv = std::fs::read_to_string(root.join(f)).expect("fixture");
        if name.starts_with("staff") {
            let r = parse_staff_csv(&csv);
            let mut doc = Map::new();
            doc.insert("english".into(), v(english_export(&csv).split('\n').collect::<Vec<_>>()));
            doc.insert("members".into(), v(&r.staff));
            doc.insert("columns".into(), v(&r.columns));
            doc.insert("isStaffExport".into(), v(r.is_staff_export));
            doc.insert("duplicates".into(), v(r.duplicates));
            doc.extend(staff_section(&r.staff));
            fixtures.insert(f.clone(), Value::Object(doc));
        } else if name.starts_with("squad") {
            let dir = f.rfind('/').map(|i| &f[..=i]).unwrap_or("");
            let scouts = parsed.get(&format!("{dir}attribute-fm27-hidden.csv")).map(Vec::as_slice);
            let players = &parsed[f];
            let fields = parse_squad_fields(&csv);
            let has_potential = players.iter().any(|p| p.potential.is_some());
            let squad_json = json!({
                "fields": fields.by_id,
                "columns": fields.columns,
                "withoutScouting": squad(players, &fields, None, has_potential),
                "withScouting": scouts.map(|s| squad(players, &fields, Some(s), has_potential)),
            });
            if let Some(Value::Object(doc)) = fixtures.get_mut(f) {
                doc.insert("squad".into(), squad_json);
            }
        }
    }
    let doc = json!({ "fixtures": fixtures, "scan": scan_section(&profiles), "static": static_section() });
    let text = serde_json::to_string(&doc).expect("json");
    match out {
        Some(path) => std::fs::write(path, text).expect("write"),
        None => println!("{text}"),
    }
}
