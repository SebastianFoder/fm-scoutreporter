//! Squad analysis's work, apart from the view (the memos of SquadClient.tsx): scoring each slot's
//! candidates, the analysis, upgrades from the scouting dataset and the trial signing. Runs on a
//! worker thread.
//!
//! A scan carries none of the squad-only CSV columns (team sheet, squad status, injuries, coach
//! stars), as in the Electron app, so those inputs stay empty; loans come from the scan.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use scoutreporter_core::Player;
use scoutreporter_core::best_xi::formations::default_formation;
use scoutreporter_core::best_xi::roles::{Role, SlotSetting, parse_slot_settings, settings_for};
use scoutreporter_core::position_slots::PositionSlot;
use scoutreporter_core::squad::analysis::{
    SquadAnalysis, SquadAnalysisInput, SquadCandidate, SquadPlayerInfo, SquadSlotInput, Unavailable, Upgrade, analyse_squad, find_upgrades,
};
use scoutreporter_core::squad::trial::{SigningTrial, compare_trial};
use serde::Serialize;

use crate::datasets::PlayersData;
use crate::screens::best_xi::basis::ScoreBasis;
use crate::screens::best_xi::compute::{position_masks, role_score, slot_bit};

/// localStorage "squadAnalysisSettings", as SquadClient.tsx stores it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SquadSettings {
    pub slots: Vec<SlotSetting>,
    pub basis: ScoreBasis,
    /// Count players out on loan at other clubs.
    pub include_loans: bool,
    /// Leave injured players out of the elevens.
    pub exclude_injured: bool,
}

impl Default for SquadSettings {
    fn default() -> Self {
        SquadSettings { slots: settings_for(&default_formation().spots), basis: ScoreBasis::Current, include_loans: false, exclude_injured: false }
    }
}

impl SquadSettings {
    pub fn from_json(raw: Option<&str>) -> Self {
        let d = SquadSettings::default();
        let Some(v) = raw.and_then(|r| serde_json::from_str::<serde_json::Value>(r).ok()) else { return d };
        SquadSettings {
            slots: v.get("slots").and_then(parse_slot_settings).unwrap_or(d.slots),
            basis: if v.get("basis").and_then(|b| b.as_str()) == Some("potential") { ScoreBasis::Potential } else { ScoreBasis::Current },
            include_loans: v.get("includeLoans").and_then(|x| x.as_bool()) == Some(true),
            exclude_injured: v.get("excludeInjured").and_then(|x| x.as_bool()) == Some(true),
        }
    }
}

/// Score every player who can play each slot on that slot's role, now and at full potential.
/// `players` are indices into `all` (position bits in `masks`).
pub fn score_slots(all: &[Player], masks: &[u16], players: &[usize], slots: &[SlotSetting], roles: &[Role], potential_basis: bool) -> Vec<SquadSlotInput> {
    let mut cache: HashMap<String, Vec<SquadCandidate>> = HashMap::new();
    slots
        .iter()
        .zip(roles)
        .map(|(s, role)| {
            let key = format!("{}|{}", s.slot.as_str(), role.id);
            let candidates = cache
                .entry(key.clone())
                .or_insert_with(|| {
                    let bit = slot_bit(s.slot);
                    players
                        .iter()
                        .filter(|&&i| masks[i] & bit != 0)
                        .map(|&i| {
                            let p = &all[i];
                            let now = role_score(p, role, false);
                            let potential = p.potential.as_ref().map(|_| role_score(p, role, true));
                            let score = match potential {
                                Some(pot) if potential_basis => pot,
                                _ => now,
                            };
                            SquadCandidate { id: p.raw.unique_id.clone(), score, potential }
                        })
                        .collect()
                })
                .clone();
            SquadSlotInput { key, candidates }
        })
        .collect()
}

/// The scouting pool (scouting players not in the squad) for one import: kept between computes,
/// so a trial or a formation change does not rebuild it.
#[derive(Default)]
pub struct ScoutPool {
    pub key: u64,
    pub masks: Vec<u16>,
    /// Indices into the scouting players.
    pub pool: Vec<usize>,
    pub by_id: Arc<HashMap<String, usize>>,
    /// Upgrade candidates per (slots, roles, basis).
    pub scored: Option<(String, Arc<Vec<SquadSlotInput>>)>,
}

/// Everything the page shows, for one set of inputs.
pub struct SquadComputed {
    pub squad: Arc<PlayersData>,
    pub scouting: Arc<PlayersData>,
    pub slots: Vec<SlotSetting>,
    pub roles: Vec<Role>,
    pub potential_basis: bool,
    pub analysis: SquadAnalysis,
    /// None without scouting players outside the squad.
    pub upgrades: Option<Vec<Upgrade>>,
    /// Squad players by Unique ID (index in the squad).
    pub squad_by_id: HashMap<String, usize>,
    /// Scouting players not in the squad, by Unique ID (index in the scouting players).
    pub scout_by_id: Arc<HashMap<String, usize>>,
    /// The trial signing (index in the scouting players) and what it changes.
    pub trial: Option<(usize, SigningTrial)>,
    /// Players out on loan.
    pub loan_count: usize,
}

impl std::fmt::Debug for SquadComputed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SquadComputed({} slots)", self.slots.len())
    }
}

impl SquadComputed {
    /// A name for an id from either dataset.
    pub fn name(&self, id: &str) -> Option<&str> {
        if let Some(&i) = self.squad_by_id.get(id) {
            return Some(&self.squad.players[i].raw.player);
        }
        self.scout_by_id.get(id).map(|&i| self.scouting.players[i].raw.player.as_str())
    }

    pub fn age(&self, id: &str) -> u16 {
        self.squad_by_id.get(id).map_or(0, |&i| self.squad.players[i].raw.age)
    }

    pub fn squad_player(&self, id: &str) -> Option<&Player> {
        self.squad_by_id.get(id).map(|&i| &self.squad.players[i])
    }

    pub fn scout(&self, id: &str) -> Option<&Player> {
        self.scout_by_id.get(id).map(|&i| &self.scouting.players[i])
    }
}

pub struct SquadInput {
    pub squad: Arc<PlayersData>,
    pub scouting: Arc<PlayersData>,
    pub settings: SquadSettings,
    pub roles: Vec<Role>,
    pub potential_basis: bool,
    pub trial_id: Option<String>,
    /// Import generation, for the scouting pool cache.
    pub generation: u64,
    pub profiles_version: u64,
}

/// The analysis for a set of players (the squad, or the squad plus one trial signing).
fn analyse(all: &[Player], masks: &[u16], players: &[usize], settings: &SquadSettings, roles: &[Role], potential_basis: bool, loan_ids: &HashSet<String>) -> SquadAnalysis {
    let mut unavailable: HashMap<String, Unavailable> = HashMap::new();
    if !settings.include_loans {
        for id in loan_ids {
            unavailable.insert(id.clone(), Unavailable::Loan);
        }
    }
    let infos = players
        .iter()
        .map(|&i| {
            let p = &all[i];
            SquadPlayerInfo { id: p.raw.unique_id.clone(), age: p.raw.age, stars: None, playing_time: None, picked_to_start: None, picked_at: None }
        })
        .collect();
    analyse_squad(&SquadAnalysisInput {
        slots: score_slots(all, masks, players, &settings.slots, roles, potential_basis),
        players: infos,
        goalkeeper_slots: settings.slots.iter().enumerate().filter(|(_, s)| s.slot == PositionSlot::GK).map(|(i, _)| i).collect(),
        potential_basis,
        unavailable,
        slot_positions: Some(settings.slots.iter().map(|s| s.slot).collect()),
    })
}

pub fn compute(input: SquadInput, pool_cache: &mut ScoutPool) -> SquadComputed {
    let SquadInput { squad, scouting, settings, roles, potential_basis, trial_id, generation, profiles_version } = input;
    let all = &squad.players;
    let masks = position_masks(all);
    let everyone: Vec<usize> = (0..all.len()).collect();
    let squad_by_id: HashMap<String, usize> = all.iter().enumerate().map(|(i, p)| (p.raw.unique_id.clone(), i)).collect();
    let loan_ids: HashSet<String> = squad.source.loaned_out.clone().unwrap_or_default().into_iter().collect();
    let analysis = analyse(all, &masks, &everyone, &settings, &roles, potential_basis, &loan_ids);

    // Scouting targets: the scan's players, minus anyone already in the squad.
    if pool_cache.key != generation || pool_cache.masks.len() != scouting.players.len() {
        let pool: Vec<usize> = (0..scouting.players.len()).filter(|&i| !squad_by_id.contains_key(&scouting.players[i].raw.unique_id)).collect();
        *pool_cache = ScoutPool {
            key: generation,
            masks: position_masks(&scouting.players),
            by_id: Arc::new(pool.iter().map(|&i| (scouting.players[i].raw.unique_id.clone(), i)).collect()),
            pool,
            scored: None,
        };
    }
    let mut upgrades = None;
    if !pool_cache.pool.is_empty() {
        let key = format!(
            "{profiles_version}|{}|{}",
            potential_basis,
            settings.slots.iter().zip(&roles).map(|(s, r)| format!("{}:{}", s.slot.as_str(), r.id)).collect::<Vec<_>>().join(",")
        );
        let scored = match &pool_cache.scored {
            Some((k, v)) if *k == key => v.clone(),
            _ => {
                let v = Arc::new(score_slots(&scouting.players, &pool_cache.masks, &pool_cache.pool, &settings.slots, &roles, potential_basis));
                pool_cache.scored = Some((key, v.clone()));
                v
            }
        };
        upgrades = Some(find_upgrades(&analysis, &scored, 0.5, 3));
    }
    // One hypothetical signing: the squad plus the trial player, scored the same way.
    let mut trial = None;
    if let Some(&ti) = trial_id.as_ref().and_then(|id| pool_cache.by_id.get(id)) {
        let mut with: Vec<Player> = all.clone();
        with.push(scouting.players[ti].clone());
        let mut with_masks = masks.clone();
        with_masks.push(pool_cache.masks[ti]);
        let ids: Vec<usize> = (0..with.len()).collect();
        let after = analyse(&with, &with_masks, &ids, &settings, &roles, potential_basis, &loan_ids);
        trial = Some((ti, compare_trial(&analysis, &after, &scouting.players[ti].raw.unique_id)));
    }

    SquadComputed {
        loan_count: loan_ids.len(),
        scout_by_id: pool_cache.by_id.clone(),
        squad,
        scouting,
        slots: settings.slots,
        roles,
        potential_basis,
        analysis,
        upgrades,
        squad_by_id,
        trial,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::best_xi::testdata::sample;
    use scoutreporter_core::best_xi::roles::{AUTO, resolve_role};
    use scoutreporter_core::fm27::benchmarks::fm27_benchmark_profiles;

    fn input(trial_id: Option<String>) -> SquadInput {
        let data = sample();
        let settings = SquadSettings::default();
        let profiles = fm27_benchmark_profiles();
        let roles: Vec<Role> = settings.slots.iter().map(|s| resolve_role(s.slot, AUTO, &profiles)).collect();
        SquadInput {
            squad: data.squad.clone().unwrap(),
            scouting: data.players.clone(),
            settings,
            roles,
            potential_basis: false,
            trial_id,
            generation: 1,
            profiles_version: 1,
        }
    }

    #[test]
    fn analyses_the_sample_squad_with_upgrades_and_a_trial() {
        let mut pool = ScoutPool::default();
        let first = compute(input(None), &mut pool);
        assert_eq!(first.analysis.slots.len(), 11);
        assert!(first.analysis.first_xi.filled > 0);
        let upgrades = first.upgrades.as_ref().expect("scouting players outside the squad");
        assert!(first.scout_by_id.keys().all(|id| !first.squad_by_id.contains_key(id)));
        if let Some(id) = upgrades.iter().flat_map(|u| &u.candidates).next().map(|c| c.id.clone()) {
            let with = compute(input(Some(id.clone())), &mut pool);
            let (_, trial) = with.trial.as_ref().unwrap();
            assert!(trial.starts_at.is_some(), "an upgrade starts");
            assert!(with.name(&id).is_some());
        }
    }

    #[test]
    fn settings_round_trip() {
        let d = SquadSettings::default();
        let json = serde_json::to_string(&d).unwrap();
        assert!(json.ends_with(r#""basis":"current","includeLoans":false,"excludeInjured":false}"#), "{json}");
        assert_eq!(SquadSettings::from_json(Some(&json)), d);
    }
}
