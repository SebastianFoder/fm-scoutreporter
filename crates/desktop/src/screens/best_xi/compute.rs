//! Best XI's work, apart from the view (the `pool` and `outcome` memos of BestXiClient.tsx, as
//! the Leptos port on `rust-rewrite` split them): per-import facts about each player (where they
//! play, their fee), role scores cached per position, role and basis, and the solve. Runs on a
//! worker thread.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use scoutreporter_core::Player;
use scoutreporter_core::best_xi::formations::default_formation;
use scoutreporter_core::best_xi::money::{Valuation, currency_prefix, parse_weekly_wage};
use scoutreporter_core::best_xi::roles::{Role, SlotSetting, parse_slot_settings, settings_for};
use scoutreporter_core::best_xi::solver::{InfeasibleReason, XiCandidate, XiOptions, XiResult, XiSlot, solve_best_xi, xi_cost_range};
use scoutreporter_core::fm27::benchmarks::weighted_average;
use scoutreporter_core::position_slots::{PositionSlot, parse_position_slots};
use scoutreporter_core::scouting::fee::{FeeStatus, fee_amount, fee_status};
use serde::Serialize;

use super::basis::ScoreBasis;

/// localStorage "bestXiSettings", as BestXiClient.tsx stores it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct XiSettings {
    pub slots: Vec<SlotSetting>,
    pub basis: ScoreBasis,
    pub valuation: Valuation,
    pub min_budget: String,
    pub max_budget: String,
    /// With a budget: also pick players whose fee the export does not give, counted as 0.
    pub include_unknown_fee: bool,
    pub excluded: Vec<String>,
}

impl Default for XiSettings {
    fn default() -> Self {
        XiSettings {
            slots: settings_for(&default_formation().spots),
            basis: ScoreBasis::Current,
            valuation: Valuation::Mid,
            min_budget: String::new(),
            max_budget: String::new(),
            include_unknown_fee: false,
            excluded: Vec::new(),
        }
    }
}

impl XiSettings {
    /// Read leniently, field by field, like loadSettings().
    pub fn from_json(raw: Option<&str>) -> Self {
        let d = XiSettings::default();
        let Some(v) = raw.and_then(|r| serde_json::from_str::<serde_json::Value>(r).ok()) else { return d };
        let s = |k: &str| v.get(k).and_then(|x| x.as_str());
        XiSettings {
            slots: v.get("slots").and_then(parse_slot_settings).unwrap_or(d.slots),
            basis: if s("basis") == Some("potential") { ScoreBasis::Potential } else { ScoreBasis::Current },
            valuation: match s("valuation") {
                Some("low") => Valuation::Low,
                Some("high") => Valuation::High,
                _ => Valuation::Mid,
            },
            min_budget: s("minBudget").unwrap_or("").to_string(),
            max_budget: s("maxBudget").unwrap_or("").to_string(),
            include_unknown_fee: v.get("includeUnknownFee").and_then(|x| x.as_bool()) == Some(true),
            excluded: v
                .get("excluded")
                .and_then(|x| x.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                .unwrap_or_default(),
        }
    }
}

/// Bit of a position in [`PlayerIndex::slots`].
pub const fn slot_bit(s: PositionSlot) -> u16 {
    1 << (s as u16)
}

/// Natural positions per player, as [`slot_bit`]s.
pub fn position_masks(players: &[Player]) -> Vec<u16> {
    players.iter().map(|p| parse_position_slots(&p.raw.position).into_iter().fold(0u16, |m, s| m | slot_bit(s))).collect()
}

/// What scoring by position needs per player, worked out once per import.
#[derive(Debug, Default)]
pub struct PlayerIndex {
    pub slots: Vec<u16>,
    pub fee: Vec<FeeStatus>,
    /// The export's currency marker ("€", "£", ...).
    pub currency: String,
}

impl PlayerIndex {
    pub fn new(players: &[Player]) -> Self {
        let currency = players
            .iter()
            .find_map(|p| currency_prefix(p.raw.transfer_value_range.as_deref()).or_else(|| currency_prefix(p.raw.wage.as_deref())))
            .unwrap_or("€")
            .to_string();
        PlayerIndex { slots: position_masks(players), fee: players.iter().map(|p| fee_status(&p.raw)).collect(), currency }
    }
}

/// A player's score on a role: today's attributes, or projected at full potential (`potential`)
/// when the player has a projection.
pub fn role_score(p: &Player, role: &Role, potential: bool) -> f64 {
    let weights = role.weights.as_slice();
    let e = role.emphasis.exponent();
    match p.potential.as_ref().filter(|_| potential) {
        Some(pp) => weighted_average(|k| pp.attributes[k] as f64, weights, e),
        None => weighted_average(|k| p.raw.attr(k) as f64, weights, e),
    }
}

/// Players who can play a position, with their score on a role: (index in the import, score).
pub type RoleScores = Arc<Vec<(u32, f64)>>;

/// Role scores per (position, role, basis), for one import and one set of profiles.
#[derive(Default)]
pub struct ScoreCache {
    map: HashMap<(PositionSlot, String, bool), RoleScores>,
}

impl ScoreCache {
    pub fn get(&mut self, players: &[Player], index: &PlayerIndex, slot: PositionSlot, role: &Role, potential: bool) -> RoleScores {
        self.map
            .entry((slot, role.id.clone(), potential))
            .or_insert_with(|| {
                let bit = slot_bit(slot);
                Arc::new(
                    players
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| index.slots[*i] & bit != 0)
                        .map(|(i, p)| (i as u32, role_score(p, role, potential)))
                        .collect(),
                )
            })
            .clone()
    }
}

/// Who can be picked, and how many are left out for their fee.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pool {
    pub eligible: Vec<bool>,
    /// Not for sale: never picked.
    pub unavailable: usize,
    /// No fee in the export ("€0" or blank).
    pub unknown_fee: usize,
}

pub fn build_pool(index: &PlayerIndex, players: &[Player], excluded: &HashSet<&str>, budget_active: bool, include_unknown_fee: bool) -> Pool {
    let mut unavailable = 0;
    let mut unknown_fee = 0;
    let eligible = index
        .fee
        .iter()
        .zip(players)
        .map(|(fee, p)| {
            if excluded.contains(p.raw.unique_id.as_str()) {
                return false;
            }
            match fee {
                FeeStatus::NotForSale => {
                    unavailable += 1;
                    false
                }
                FeeStatus::Unknown => {
                    unknown_fee += 1;
                    // Without a budget the cost does not matter; with one, an unknown fee is not "free".
                    !budget_active || include_unknown_fee
                }
                _ => true,
            }
        })
        .collect();
    Pool { eligible, unavailable, unknown_fee }
}

#[derive(Clone, Debug, PartialEq)]
pub struct XiPick {
    pub setting: SlotSetting,
    pub role: Role,
    /// Index in the import.
    pub player: usize,
    pub score: f64,
    pub cost: f64,
    /// The export gives no fee: counted as 0, but unresolved.
    pub fee_unknown: bool,
    pub wage: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Ok { picks: Vec<XiPick>, total_score: f64, total_cost: f64, optimal: bool, gap: f64 },
    Slots { unfilled: Vec<SlotSetting> },
    Budget { range: Option<(f64, f64)> },
}

pub struct SolveInput<'a> {
    pub players: &'a [Player],
    pub index: &'a PlayerIndex,
    pub pool: &'a Pool,
    pub slots: &'a [SlotSetting],
    pub roles: &'a [Role],
    pub potential: bool,
    pub valuation: Valuation,
    pub min_budget: Option<f64>,
    pub max_budget: Option<f64>,
}

/// The best eleven for the settings.
pub fn solve(input: &SolveInput, cache: &mut ScoreCache) -> Outcome {
    let SolveInput { players, index, pool, slots, roles, potential, valuation, .. } = *input;
    let mut groups: Vec<(String, Vec<XiCandidate>)> = Vec::new();
    let mut slot_group: Vec<usize> = Vec::with_capacity(slots.len());
    for (setting, role) in slots.iter().zip(roles) {
        let key = format!("{}|{}", setting.slot.as_str(), role.id);
        if let Some(g) = groups.iter().position(|(k, _)| *k == key) {
            slot_group.push(g);
            continue;
        }
        let scores = cache.get(players, index, setting.slot, role, potential);
        let candidates = scores
            .iter()
            .filter(|(i, _)| pool.eligible[*i as usize])
            .map(|&(i, score)| XiCandidate { id: i.to_string(), score, cost: fee_amount(index.fee[i as usize], valuation).unwrap_or(0.0) })
            .collect();
        slot_group.push(groups.len());
        groups.push((key, candidates));
    }
    let xi_slots: Vec<XiSlot> = slot_group.iter().map(|&g| XiSlot { key: &groups[g].0, candidates: &groups[g].1 }).collect();
    let opts = XiOptions { min_budget: input.min_budget, max_budget: input.max_budget, ..Default::default() };
    match solve_best_xi(&xi_slots, &opts) {
        XiResult::Infeasible { reason: InfeasibleReason::Slots, unfilled } => {
            Outcome::Slots { unfilled: unfilled.into_iter().map(|i| slots[i].clone()).collect() }
        }
        XiResult::Infeasible { .. } => Outcome::Budget { range: xi_cost_range(&xi_slots) },
        XiResult::Ok { picks, total_score, total_cost, optimal, gap } => Outcome::Ok {
            picks: picks
                .into_iter()
                .enumerate()
                .map(|(i, c)| {
                    let player: usize = c.id.parse().unwrap_or(0);
                    XiPick {
                        setting: slots[i].clone(),
                        role: roles[i].clone(),
                        player,
                        score: c.score,
                        cost: c.cost,
                        fee_unknown: index.fee[player] == FeeStatus::Unknown,
                        wage: parse_weekly_wage(players[player].raw.wage.as_deref()),
                    }
                })
                .collect(),
            total_score,
            total_cost,
            optimal,
            gap,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::best_xi::testdata::sample_players;
    use scoutreporter_core::best_xi::roles::{AUTO, resolve_role};
    use scoutreporter_core::fm27::benchmarks::fm27_benchmark_profiles;

    fn run(players: &[Player], min: Option<f64>, max: Option<f64>) -> Outcome {
        let index = PlayerIndex::new(players);
        let pool = build_pool(&index, players, &HashSet::new(), min.is_some() || max.is_some(), true);
        let slots = settings_for(&default_formation().spots);
        let profiles = fm27_benchmark_profiles();
        let roles: Vec<Role> = slots.iter().map(|s| resolve_role(s.slot, AUTO, &profiles)).collect();
        let input = SolveInput {
            players,
            index: &index,
            pool: &pool,
            slots: &slots,
            roles: &roles,
            potential: false,
            valuation: Valuation::Mid,
            min_budget: min,
            max_budget: max,
        };
        solve(&input, &mut ScoreCache::default())
    }

    #[test]
    fn picks_eleven_distinct_players_at_natural_positions() {
        let players = sample_players();
        let Outcome::Ok { picks, total_score, .. } = run(&players.players, None, None) else { panic!("expected a line-up") };
        assert_eq!(picks.len(), 11);
        let ids: HashSet<usize> = picks.iter().map(|p| p.player).collect();
        assert_eq!(ids.len(), 11);
        assert!((picks.iter().map(|p| p.score).sum::<f64>() - total_score).abs() < 1e-6);
        for p in &picks {
            assert!(parse_position_slots(&players.players[p.player].raw.position).contains(&p.setting.slot));
        }
    }

    #[test]
    fn a_budget_is_kept_or_reported() {
        let players = sample_players();
        let Outcome::Ok { total_cost, .. } = run(&players.players, None, None) else { panic!() };
        match run(&players.players, None, Some(total_cost / 2.0)) {
            Outcome::Ok { total_cost: c, .. } => assert!(c <= total_cost / 2.0 + 1e-6),
            Outcome::Budget { .. } => {}
            Outcome::Slots { .. } => panic!("slots can be filled"),
        }
        assert!(matches!(run(&players.players, None, Some(-1.0)), Outcome::Budget { .. }));
    }

    #[test]
    fn settings_json_matches_the_react_format() {
        let d = XiSettings::default();
        let json = serde_json::to_string(&d).unwrap();
        assert!(json.starts_with(r#"{"slots":[{"spot":"GK","slot":"GK","role":"auto"},"#), "{json}");
        assert!(json.ends_with(r#""basis":"current","valuation":"mid","minBudget":"","maxBudget":"","includeUnknownFee":false,"excluded":[]}"#), "{json}");
        assert_eq!(XiSettings::from_json(Some(&json)), d);
        let odd = r#"{"basis":"potential","valuation":"high","minBudget":"5M","includeUnknownFee":true,"excluded":["1",2,"3"],"slots":"x"}"#;
        let s = XiSettings::from_json(Some(odd));
        assert_eq!(s.basis, ScoreBasis::Potential);
        assert_eq!(s.valuation, Valuation::High);
        assert_eq!(s.min_budget, "5M");
        assert!(s.include_unknown_fee);
        assert_eq!(s.excluded, vec!["1".to_string(), "3".to_string()]);
        assert_eq!(s.slots, d.slots);
    }

    /// Timings on a stored scan: `SR_BENCH_SCANS=<scans folder> SR_BENCH_ID=<scan id> cargo test -p
    /// scoutreporter-desktop --release bench_full_scan -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs a stored full scan"]
    fn bench_full_scan() {
        use scoutreporter_core::best_xi::formations::formations;
        use scoutreporter_core::best_xi::money::parse_budget_input;
        let (Ok(dir), Ok(id)) = (std::env::var("SR_BENCH_SCANS"), std::env::var("SR_BENCH_ID")) else { return };
        let req = crate::datasets::LoadRequest { id, generation: 1, ..Default::default() };
        let t = std::time::Instant::now();
        let data = crate::datasets::load(std::path::Path::new(&dir), &req).unwrap();
        println!("load {:?}: {} players", t.elapsed(), data.players.len());
        let players = &data.players.players;
        let profiles = fm27_benchmark_profiles();
        let mut cache = ScoreCache::default();
        let t = std::time::Instant::now();
        let index = PlayerIndex::new(players);
        println!("index {:?}", t.elapsed());
        let run = |name: &str, f: &str, max: &str, potential: bool, cache: &mut ScoreCache| {
            let slots = settings_for(&formations().iter().find(|x| x.id == f).unwrap().spots);
            let roles: Vec<Role> = slots.iter().map(|s| resolve_role(s.slot, AUTO, &profiles)).collect();
            let max = parse_budget_input(max).value;
            let t = std::time::Instant::now();
            let pool = build_pool(&index, players, &HashSet::new(), max.is_some(), false);
            let input = SolveInput { players, index: &index, pool: &pool, slots: &slots, roles: &roles, potential, valuation: Valuation::Mid, min_budget: None, max_budget: max };
            let out = solve(&input, cache);
            let total = match out {
                Outcome::Ok { total_score, optimal, .. } => format!("{total_score:.1} optimal {optimal}"),
                o => format!("{o:?}"),
            };
            println!("{name:<28} {:>8.1} ms  {total}", t.elapsed().as_secs_f64() * 1000.0);
        };
        run("4-2-3-1 (cold)", "4-2-3-1", "", false, &mut cache);
        run("4-2-3-1 (warm)", "4-2-3-1", "", false, &mut cache);
        for f in ["4-4-2", "4-3-3", "3-5-2", "5-3-2-wb", "4-1-2-1-2"] {
            run(f, f, "", false, &mut cache);
        }
        for b in ["200M", "50M", "20M", "10M", "5M"] {
            run(&format!("4-2-3-1 max {b}"), "4-2-3-1", b, false, &mut cache);
        }
        run("4-4-2 max 50M", "4-4-2", "50M", false, &mut cache);
        run("4-2-3-1 potential (cold)", "4-2-3-1", "", true, &mut cache);
        run("4-2-3-1 potential 50M", "4-2-3-1", "50M", true, &mut cache);
    }
}
