//! Squad analysis for one formation (port of squad/analysis.ts): the strongest eleven, the strongest
//! eleven from who is left (the cover), and what that says about each position. Players only count at
//! their natural positions, the same rule as Best XI.

use crate::best_xi::solver::{XiCandidate, XiOptions, XiResult, XiSlot, solve_best_xi};
use crate::position_slots::PositionSlot;
use crate::squad::squad_fields::{StatusTier, status_tier};
use crate::util::js_cmp;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// A squad player who can play a slot, scored on that slot's role (1-20).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SquadCandidate {
    pub id: String,
    pub score: f64,
    /// Score on the same role at projected full potential; None without CA/PA.
    pub potential: Option<f64>,
}

impl SquadCandidate {
    pub fn new(id: impl Into<String>, score: f64, potential: Option<f64>) -> Self {
        SquadCandidate { id: id.into(), score, potential }
    }
}

pub type Pick = SquadCandidate;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SquadSlotInput {
    /// Slots with the same key share a position and role, and so the same candidates.
    pub key: String,
    pub candidates: Vec<SquadCandidate>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct CoachStars {
    pub ability: f64,
    pub potential: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SquadPlayerInfo {
    pub id: String,
    pub age: u16,
    /// The coach's star ratings (relative to the squad), from a Squad view export.
    pub stars: Option<CoachStars>,
    /// Agreed playing time (squad status), from a Squad view export.
    pub playing_time: Option<String>,
    /// In the starting eleven of the FM team sheet; None when the export has no Picked column.
    pub picked_to_start: Option<bool>,
    /// Where the FM team sheet starts them ("D (C)" to DC), when it does.
    pub picked_at: Option<PositionSlot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Unavailable {
    Loan,
    Injured,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SquadAnalysisInput {
    pub slots: Vec<SquadSlotInput>,
    pub players: Vec<SquadPlayerInfo>,
    /// Index of the goalkeeper slot(s): keepers age later and need cover more.
    pub goalkeeper_slots: Vec<usize>,
    /// Scores are already at full potential, so there is no separate prospect check.
    pub potential_basis: bool,
    /// Players who cannot be picked now; they stay out of both elevens.
    pub unavailable: HashMap<String, Unavailable>,
    /// The export position each slot needs, to pair changes to the FM team sheet by position.
    pub slot_positions: Option<Vec<PositionSlot>>,
}

/// A candidate who is not this slot's starter or backup, and which eleven (1 or 2) they are in, if any.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OtherPick {
    #[serde(flatten)]
    pub pick: Pick,
    pub xi: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SlotReport {
    pub key: String,
    pub starter: Option<Pick>,
    pub backup: Option<Pick>,
    /// Other available squad players who can play here, best first (starters elsewhere included).
    pub others: Vec<OtherPick>,
    /// Available squad players who can play here.
    pub natural: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    High,
    Medium,
    Info,
}

/// A pick with the player's age.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AgedPick {
    #[serde(flatten)]
    pub pick: Pick,
    pub age: u16,
}

/// Why a young player counts as a prospect: their projection beats what the starter will be. With
/// CA/PA that is the starter's own projection (their current score once they stop growing); without
/// it, the coach's stars: potential a full star above the starter's ability and above their potential.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "by", rename_all = "camelCase")]
pub enum ProspectBasis {
    #[serde(rename_all = "camelCase")]
    Attributes { projected: f64, against: f64, starter_at_potential: bool },
    #[serde(rename_all = "camelCase")]
    Stars { potential_stars: f64, starter_ability: f64, starter_potential: f64 },
}

impl ProspectBasis {
    /// How far a prospect outgrows the starter, to rank them.
    fn margin(&self) -> f64 {
        match *self {
            ProspectBasis::Attributes { projected, against, .. } => projected - against,
            ProspectBasis::Stars { potential_stars, starter_ability, starter_potential } => {
                potential_stars - starter_ability.max(starter_potential)
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum FindingKind {
    Empty {
        count: usize,
    },
    Weak {
        starter: Pick,
        gap: f64,
    },
    NoCover {
        starter: Pick,
    },
    DropOff {
        starter: Pick,
        backup: Pick,
        gap: f64,
    },
    Ageing {
        starter: Pick,
        age: u16,
        successor: Option<AgedPick>,
    },
    Prospect {
        starter: Pick,
        prospect: AgedPick,
        basis: ProspectBasis,
    },
    /// Starts in this eleven on a squad status that promises little football.
    StatusStarting {
        starter: Pick,
        playing_time: String,
    },
    /// Promised a starting place (squad status) but not in the first eleven. `xi` is 2 when they are
    /// in the second eleven.
    StatusBenched {
        id: String,
        playing_time: String,
        xi: Option<u8>,
    },
}

impl FindingKind {
    /// "empty", "weak", "no-cover", "drop-off", "ageing", "prospect", "status-starting", "status-benched".
    pub fn name(&self) -> &'static str {
        match self {
            FindingKind::Empty { .. } => "empty",
            FindingKind::Weak { .. } => "weak",
            FindingKind::NoCover { .. } => "no-cover",
            FindingKind::DropOff { .. } => "drop-off",
            FindingKind::Ageing { .. } => "ageing",
            FindingKind::Prospect { .. } => "prospect",
            FindingKind::StatusStarting { .. } => "status-starting",
            FindingKind::StatusBenched { .. } => "status-benched",
        }
    }

    fn order(&self) -> u8 {
        match self {
            FindingKind::Empty { .. } => 0,
            FindingKind::NoCover { .. } => 1,
            FindingKind::Weak { .. } => 2,
            FindingKind::DropOff { .. } => 3,
            FindingKind::Ageing { .. } => 4,
            FindingKind::StatusBenched { .. } => 5,
            FindingKind::Prospect { .. } => 6,
            FindingKind::StatusStarting { .. } => 7,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub severity: Severity,
    /// The slot it is about (for status-benched: where the player fits best, if anywhere).
    pub index: Option<usize>,
    pub kind: FindingKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum MemberStatus {
    /// Projected to beat the starter at full potential (or rated well above them by the coach).
    Prospect,
    /// 21 or younger, not (yet) projected to start.
    Young,
    /// Not in either eleven.
    Surplus,
    /// No natural position in this formation.
    NoFit,
    Loan,
    Injured,
}

impl MemberStatus {
    fn order(self) -> u8 {
        match self {
            MemberStatus::Prospect => 0,
            MemberStatus::Young => 1,
            MemberStatus::Surplus => 2,
            MemberStatus::NoFit => 3,
            MemberStatus::Injured => 4,
            MemberStatus::Loan => 5,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SquadMember {
    pub id: String,
    pub age: u16,
    /// Slot they fit best: the one where they are closest to the starter.
    pub index: Option<usize>,
    pub score: Option<f64>,
    pub potential: Option<f64>,
    /// Score minus that slot's starter (negative = below).
    pub gap: Option<f64>,
    pub status: MemberStatus,
}

/// A player FM starts now, at the slot a change is about.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamSheetPlayer {
    pub id: String,
    /// Where FM starts them.
    pub picked_at: Option<PositionSlot>,
    /// Their score at this slot, or None when it is not one of their natural positions.
    pub score: Option<f64>,
}

/// One change from the FM team sheet to this first eleven, at a slot: who comes in, who makes way.
/// `same_position` is true when the player making way starts at this very position in FM; otherwise
/// the pairing is the closest one left (FM plays a different shape, or a slot is empty).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamSheetChange {
    pub index: Option<usize>,
    #[serde(rename = "in")]
    pub incoming: Option<Pick>,
    pub out: Option<TeamSheetPlayer>,
    pub same_position: bool,
}

/// A player who starts in both, but at another position in FM.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TeamSheetMove {
    pub index: usize,
    pub id: String,
    pub from: Option<PositionSlot>,
}

/// The first eleven next to the starting eleven on the FM team sheet.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionComparison {
    /// Players in both.
    pub matching: usize,
    /// In this first eleven but not starting in FM.
    pub not_picked: Vec<String>,
    /// Starting in FM but not in this first eleven.
    pub dropped: Vec<String>,
    /// Who replaces whom, position by position.
    pub changes: Vec<TeamSheetChange>,
    pub moves: Vec<TeamSheetMove>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct XiSummary {
    pub average: Option<f64>,
    pub filled: usize,
    /// First eleven only.
    pub average_age: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SquadAnalysis {
    pub slots: Vec<SlotReport>,
    pub first_xi: XiSummary,
    pub second_xi: XiSummary,
    pub findings: Vec<Finding>,
    /// Squad players in neither eleven, unavailable players included.
    pub rest: Vec<SquadMember>,
    /// None when the export has no team sheet (no Picked column, or nobody picked).
    pub selection: Option<SelectionComparison>,
}

/// A starter this far below the eleven's average is its weak link.
pub const WEAK_GAP: f64 = 1.0;
/// A backup this far below the starter is a real drop when he plays.
pub const DROP_OFF_GAP: f64 = 1.5;
/// Starters from this age decline within a season or two.
pub const AGEING_AGE: u16 = 31;
pub const AGEING_AGE_GK: u16 = 34;
/// Youngest-side cut-off for a successor or prospect.
pub const YOUNG_AGE: u16 = 23;
pub const DEVELOPMENT_AGE: u16 = 21;
/// A successor this close to the starter is ready to step in.
const SUCCESSOR_MARGIN: f64 = 0.5;
/// A prospect must project at least this much above the starter.
const PROSPECT_MARGIN: f64 = 0.5;
/// Without CA/PA: a prospect's potential stars must beat the starter's ability stars by this much.
pub const STAR_MARGIN: f64 = 1.0;

const GAP_ID: &str = "__gap|";
const GAP_SCORE: f64 = -1000.0;

fn mean(xs: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, n) = xs.fold((0.0, 0usize), |(s, n), x| (s + x, n + 1));
    if n > 0 { Some(sum / n as f64) } else { None }
}

/// Best eleven from the candidates not in `exclude`, leaving a slot empty (None) when nobody can play it.
pub fn pick_eleven(slots: &[SquadSlotInput], exclude: &HashSet<String>) -> Vec<Option<Pick>> {
    // Per key: the candidate list (the first slot's), the eligible candidates plus one stand-in per
    // slot of the key, scored so low that a real player always wins.
    let mut keys: Vec<&str> = Vec::new();
    let mut per_key: Vec<usize> = Vec::new();
    let mut first_of_key: Vec<usize> = Vec::new();
    let key_index: Vec<usize> = slots
        .iter()
        .enumerate()
        .map(|(i, s)| match keys.iter().position(|k| *k == s.key) {
            Some(k) => {
                per_key[k] += 1;
                k
            }
            None => {
                keys.push(&s.key);
                per_key.push(1);
                first_of_key.push(i);
                keys.len() - 1
            }
        })
        .collect();
    let lists: Vec<Vec<XiCandidate>> = keys
        .iter()
        .enumerate()
        .map(|(k, key)| {
            let s = &slots[first_of_key[k]];
            let mut list: Vec<XiCandidate> = s
                .candidates
                .iter()
                .filter(|c| !exclude.contains(&c.id))
                .map(|c| XiCandidate { id: c.id.clone(), score: c.score, cost: 0.0 })
                .collect();
            for j in 0..per_key[k] {
                list.push(XiCandidate { id: format!("{GAP_ID}{key}|{j}"), score: GAP_SCORE, cost: 0.0 });
            }
            list
        })
        .collect();
    let xi: Vec<XiSlot> = key_index.iter().map(|&k| XiSlot { key: keys[k], candidates: &lists[k] }).collect();

    match solve_best_xi(&xi, &XiOptions::default()) {
        XiResult::Ok { picks, .. } => picks
            .iter()
            .enumerate()
            .map(|(i, c)| {
                if c.id.starts_with(GAP_ID) {
                    return None;
                }
                slots[first_of_key[key_index[i]]].candidates.iter().find(|x| x.id == c.id).cloned()
            })
            .collect(),
        XiResult::Infeasible { .. } => vec![None; slots.len()],
    }
}

/// Analyse the squad for one formation.
pub fn analyse_squad(input: &SquadAnalysisInput) -> SquadAnalysis {
    let unavailable = &input.unavailable;
    let slots: Vec<SquadSlotInput> = input
        .slots
        .iter()
        .map(|s| SquadSlotInput {
            key: s.key.clone(),
            candidates: s.candidates.iter().filter(|c| !unavailable.contains_key(&c.id)).cloned().collect(),
        })
        .collect();
    let mut info: HashMap<&str, &SquadPlayerInfo> = HashMap::new();
    for p in &input.players {
        info.insert(p.id.as_str(), p);
    }
    let age_of = |id: &str| info.get(id).map_or(0, |p| p.age);
    let stars_of = |id: &str| info.get(id).and_then(|p| p.stars);
    let gk_slots: HashSet<usize> = input.goalkeeper_slots.iter().copied().collect();

    let first = pick_eleven(&slots, &HashSet::new());
    let first_ids: HashSet<String> = first.iter().flatten().map(|p| p.id.clone()).collect();
    let second = pick_eleven(&slots, &first_ids);
    let second_ids: HashSet<String> = second.iter().flatten().map(|p| p.id.clone()).collect();

    let reports: Vec<SlotReport> = slots
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let starter = first[i].clone();
            let backup = second[i].clone();
            let mut others: Vec<&SquadCandidate> = s
                .candidates
                .iter()
                .filter(|c| {
                    starter.as_ref().is_none_or(|p| p.id != c.id) && backup.as_ref().is_none_or(|p| p.id != c.id)
                })
                .collect();
            others.sort_by(|a, b| js_cmp(b.score - a.score));
            let others = others
                .into_iter()
                .map(|c| OtherPick {
                    pick: c.clone(),
                    xi: if first_ids.contains(&c.id) {
                        Some(1)
                    } else if second_ids.contains(&c.id) {
                        Some(2)
                    } else {
                        None
                    },
                })
                .collect();
            SlotReport { key: s.key.clone(), starter, backup, others, natural: s.candidates.len() }
        })
        .collect();

    let starters: Vec<&Pick> = first.iter().flatten().collect();
    let backups: Vec<&Pick> = second.iter().flatten().collect();
    let xi_average = mean(starters.iter().map(|p| p.score));

    // Would a candidate outgrow this starter, by projected attributes or else by the coach's stars?
    let prospect_against = |c: &Pick, starter: &Pick| -> Option<ProspectBasis> {
        if input.potential_basis {
            return None;
        }
        if let Some(cp) = c.potential {
            let starter_at_potential = starter.potential.is_some_and(|p| p > starter.score);
            let against = if starter_at_potential { starter.potential.unwrap_or(starter.score) } else { starter.score };
            return if cp >= against + PROSPECT_MARGIN {
                Some(ProspectBasis::Attributes { projected: cp, against, starter_at_potential })
            } else {
                None
            };
        }
        let mine = stars_of(&c.id)?;
        let theirs = stars_of(&starter.id)?;
        if mine.potential >= theirs.ability + STAR_MARGIN && mine.potential > theirs.potential {
            Some(ProspectBasis::Stars {
                potential_stars: mine.potential,
                starter_ability: theirs.ability,
                starter_potential: theirs.potential,
            })
        } else {
            None
        }
    };

    let mut findings: Vec<Finding> = Vec::new();
    let mut empty_keys: HashSet<&str> = HashSet::new();
    for (i, r) in reports.iter().enumerate() {
        let gk = gk_slots.contains(&i);
        let Some(starter) = &r.starter else {
            if empty_keys.insert(r.key.as_str()) {
                let count = reports.iter().filter(|x| x.key == r.key && x.starter.is_none()).count();
                findings.push(Finding { severity: Severity::High, index: Some(i), kind: FindingKind::Empty { count } });
            }
            continue;
        };

        if let Some(avg) = xi_average
            && starters.len() > 1
        {
            let gap = avg - starter.score;
            if gap >= WEAK_GAP {
                findings.push(Finding {
                    severity: if gap >= 1.5 * WEAK_GAP { Severity::High } else { Severity::Medium },
                    index: Some(i),
                    kind: FindingKind::Weak { starter: starter.clone(), gap },
                });
            }
        }

        match &r.backup {
            None => findings.push(Finding {
                severity: if gk { Severity::High } else { Severity::Medium },
                index: Some(i),
                kind: FindingKind::NoCover { starter: starter.clone() },
            }),
            Some(backup) => {
                let gap = starter.score - backup.score;
                if gap >= DROP_OFF_GAP {
                    findings.push(Finding {
                        severity: if gap >= 2.0 * DROP_OFF_GAP { Severity::High } else { Severity::Medium },
                        index: Some(i),
                        kind: FindingKind::DropOff { starter: starter.clone(), backup: backup.clone(), gap },
                    });
                }
            }
        }

        let age = age_of(&starter.id);
        if age >= if gk { AGEING_AGE_GK } else { AGEING_AGE } {
            // Anyone young who already plays near the starter's level, or will at full potential.
            let mut successors: Vec<AgedPick> = r
                .backup
                .iter()
                .chain(r.others.iter().map(|o| &o.pick))
                .filter(|c| c.id != starter.id)
                .map(|c| AgedPick { pick: c.clone(), age: age_of(&c.id) })
                .filter(|c| c.age <= YOUNG_AGE)
                .filter(|c| {
                    c.pick.score.max(c.pick.potential.unwrap_or(f64::NEG_INFINITY)) >= starter.score - SUCCESSOR_MARGIN
                })
                .collect();
            successors.sort_by(|a, b| js_cmp(b.pick.score - a.pick.score));
            let successor = successors.into_iter().next();
            findings.push(Finding {
                severity: if successor.is_some() { Severity::Info } else { Severity::Medium },
                index: Some(i),
                kind: FindingKind::Ageing { starter: starter.clone(), age, successor },
            });
        }

        if let Some(pt) = info.get(starter.id.as_str()).and_then(|p| p.playing_time.as_deref())
            && !pt.is_empty()
            && status_tier(Some(pt)) == StatusTier::Backup
        {
            findings.push(Finding {
                severity: Severity::Info,
                index: Some(i),
                kind: FindingKind::StatusStarting { starter: starter.clone(), playing_time: pt.to_string() },
            });
        }
    }

    // Prospects: young players outside the first eleven who will outgrow a position's weakest starter.
    // Each position gets at most one, and each prospect is named once, where they outgrow it most.
    struct Opt<'a> {
        key: &'a str,
        index: usize,
        starter: &'a Pick,
        c: &'a Pick,
        basis: ProspectBasis,
    }
    let mut options: Vec<Opt> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for r in &reports {
        if !seen.insert(r.key.as_str()) {
            continue;
        }
        let mut weakest: Option<(usize, &Pick)> = None;
        for (j, x) in reports.iter().enumerate() {
            if x.key != r.key {
                continue;
            }
            let Some(s) = &x.starter else { continue };
            if weakest.is_none_or(|(_, w)| s.score < w.score) {
                weakest = Some((j, s));
            }
        }
        let Some((wj, target)) = weakest else { continue };
        for c in &slots[wj].candidates {
            if first_ids.contains(&c.id) || age_of(&c.id) > YOUNG_AGE {
                continue;
            }
            if let Some(basis) = prospect_against(c, target) {
                options.push(Opt { key: &r.key, index: wj, starter: target, c, basis });
            }
        }
    }
    // Projected attributes before stars, then the biggest margin.
    let is_stars = |b: &ProspectBasis| matches!(b, ProspectBasis::Stars { .. }) as i32;
    options.sort_by(|p, q| {
        (is_stars(&p.basis) - is_stars(&q.basis)).cmp(&0).then_with(|| js_cmp(q.basis.margin() - p.basis.margin()))
    });
    let mut key_taken: HashSet<&str> = HashSet::new();
    let mut prospect_taken: HashSet<&str> = HashSet::new();
    for o in &options {
        if key_taken.contains(o.key) || prospect_taken.contains(o.c.id.as_str()) {
            continue;
        }
        key_taken.insert(o.key);
        prospect_taken.insert(&o.c.id);
        findings.push(Finding {
            severity: Severity::Info,
            index: Some(o.index),
            kind: FindingKind::Prospect {
                starter: o.starter.clone(),
                prospect: AgedPick { pick: o.c.clone(), age: age_of(&o.c.id) },
                basis: o.basis,
            },
        });
    }

    // Everyone else: where they fit best and how far off the starter they are.
    // Each slot's candidates by id (the first one with an id, as a linear search would find), so a
    // squad of a whole database is not quadratic.
    let by_id: Vec<HashMap<&str, &SquadCandidate>> = input
        .slots
        .iter()
        .map(|s| {
            let mut m: HashMap<&str, &SquadCandidate> = HashMap::with_capacity(s.candidates.len());
            for c in &s.candidates {
                m.entry(c.id.as_str()).or_insert(c);
            }
            m
        })
        .collect();
    let mut rest: Vec<SquadMember> = Vec::new();
    for p in &input.players {
        if first_ids.contains(&p.id) || second_ids.contains(&p.id) {
            continue;
        }
        let mut best: Option<(usize, &Pick, f64)> = None;
        for (i, candidates) in by_id.iter().enumerate() {
            let Some(&c) = candidates.get(p.id.as_str()) else { continue };
            let gap = c.score - first[i].as_ref().map_or(0.0, |f| f.score);
            if best.is_none_or(|b| gap > b.2) {
                best = Some((i, c, gap));
            }
        }
        let away = unavailable.get(&p.id).copied();
        let status = match (away, best) {
            (Some(Unavailable::Loan), _) => MemberStatus::Loan,
            (Some(Unavailable::Injured), _) => MemberStatus::Injured,
            (None, None) => MemberStatus::NoFit,
            (None, Some((bi, bc, _))) => {
                if first[bi].as_ref().is_some_and(|starts_at| prospect_against(bc, starts_at).is_some()) {
                    MemberStatus::Prospect
                } else if p.age <= DEVELOPMENT_AGE {
                    MemberStatus::Young
                } else {
                    MemberStatus::Surplus
                }
            }
        };
        rest.push(SquadMember {
            id: p.id.clone(),
            age: p.age,
            index: best.map(|b| b.0),
            score: best.map(|b| b.1.score),
            potential: best.and_then(|b| b.1.potential),
            gap: best.map(|b| b.2),
            status,
        });

        // Promised a starting place but not in the first eleven.
        if away.is_none()
            && let Some(pt) = p.playing_time.as_deref().filter(|s| !s.is_empty())
            && status_tier(Some(pt)) == StatusTier::Starter
        {
            findings.push(Finding {
                severity: Severity::Medium,
                index: best.map(|b| b.0),
                kind: FindingKind::StatusBenched { id: p.id.clone(), playing_time: pt.into(), xi: None },
            });
        }
    }
    let mut second_seen: HashSet<&str> = HashSet::new();
    for id in second.iter().flatten().map(|p| p.id.as_str()) {
        if !second_seen.insert(id) {
            continue;
        }
        let Some(p) = info.get(id) else { continue };
        if let Some(pt) = p.playing_time.as_deref().filter(|s| !s.is_empty())
            && status_tier(Some(pt)) == StatusTier::Starter
            && !unavailable.contains_key(id)
        {
            findings.push(Finding {
                severity: Severity::Medium,
                index: second.iter().position(|x| x.as_ref().is_some_and(|x| x.id == id)),
                kind: FindingKind::StatusBenched { id: id.to_string(), playing_time: pt.into(), xi: Some(2) },
            });
        }
    }

    findings.sort_by(|a, b| {
        a.severity
            .cmp(&b.severity)
            .then_with(|| a.kind.order().cmp(&b.kind.order()))
            .then_with(|| a.index.unwrap_or(99).cmp(&b.index.unwrap_or(99)))
    });
    rest.sort_by(|a, b| {
        a.status
            .order()
            .cmp(&b.status.order())
            .then_with(|| js_cmp(b.gap.unwrap_or(f64::NEG_INFINITY) - a.gap.unwrap_or(f64::NEG_INFINITY)))
            .then_with(|| a.age.cmp(&b.age))
    });

    let fm_starters: Vec<&str> =
        input.players.iter().filter(|p| p.picked_to_start == Some(true)).map(|p| p.id.as_str()).collect();
    let selection = if fm_starters.is_empty() {
        None
    } else {
        let mut fm: Vec<&str> = Vec::new();
        for id in &fm_starters {
            if !fm.contains(id) {
                fm.push(id);
            }
        }
        let (changes, moves) = pair_team_sheet(input, &first, &fm);
        Some(SelectionComparison {
            matching: starters.iter().filter(|p| fm.contains(&p.id.as_str())).count(),
            not_picked: starters.iter().filter(|p| !fm.contains(&p.id.as_str())).map(|p| p.id.clone()).collect(),
            dropped: fm_starters.iter().filter(|id| !first_ids.contains(**id)).map(|id| id.to_string()).collect(),
            changes,
            moves,
        })
    };

    SquadAnalysis {
        first_xi: XiSummary {
            average: xi_average,
            filled: starters.len(),
            average_age: mean(starters.iter().map(|p| age_of(&p.id) as f64)),
        },
        second_xi: XiSummary {
            average: mean(backups.iter().map(|p| p.score)),
            filled: backups.len(),
            average_age: None,
        },
        slots: reports,
        findings,
        rest,
        selection,
    }
}

/// An upgrade option at a position.
#[derive(Clone, Debug, PartialEq)]
pub struct Upgrade {
    pub key: String,
    /// Slots of this key; the comparison is with the weakest starter among them.
    pub indices: Vec<usize>,
    pub starter: Option<Pick>,
    pub candidates: Vec<Pick>,
}

/// Players from another pool (e.g. the scouting import) who would beat the weakest starter at each
/// position by `margin` (default 0.5), at most `limit` (default 3) per position.
pub fn find_upgrades(analysis: &SquadAnalysis, pool: &[SquadSlotInput], margin: f64, limit: usize) -> Vec<Upgrade> {
    let mut out: Vec<Upgrade> = Vec::new();
    for (i, r) in analysis.slots.iter().enumerate() {
        match out.iter_mut().find(|u| u.key == r.key) {
            None => out.push(Upgrade {
                key: r.key.clone(),
                indices: vec![i],
                starter: r.starter.clone(),
                candidates: Vec::new(),
            }),
            Some(u) => {
                u.indices.push(i);
                let replace = match (&r.starter, &u.starter) {
                    (None, _) => true,
                    (Some(rs), Some(us)) => rs.score < us.score,
                    (Some(_), None) => false,
                };
                if replace {
                    u.starter = r.starter.clone();
                }
            }
        }
    }
    for u in &mut out {
        let bar = u.starter.as_ref().map_or(f64::NEG_INFINITY, |s| s.score) + margin;
        let cands: &[SquadCandidate] = pool.get(u.indices[0]).map_or(&[], |s| &s.candidates);
        let mut picked: Vec<Pick> = cands.iter().filter(|c| c.score >= bar).cloned().collect();
        picked.sort_by(|a, b| js_cmp(b.score - a.score));
        picked.truncate(limit);
        u.candidates = picked;
    }
    out
}

/// Pair the first eleven with the FM team sheet. Each newcomer replaces the FM starter at the same
/// position when there is one; the rest are paired with whoever is left, preferring someone who can
/// play the slot naturally.
fn pair_team_sheet(
    input: &SquadAnalysisInput,
    first: &[Option<Pick>],
    fm: &[&str],
) -> (Vec<TeamSheetChange>, Vec<TeamSheetMove>) {
    let at = |i: usize| input.slot_positions.as_ref().and_then(|s| s.get(i).copied());
    let mut picked_at: HashMap<&str, Option<PositionSlot>> = HashMap::new();
    for p in &input.players {
        picked_at.insert(p.id.as_str(), p.picked_at);
    }
    let picked_of = |id: &str| picked_at.get(id).copied().flatten();
    let ours: HashSet<&str> = first.iter().flatten().map(|p| p.id.as_str()).collect();
    let score_at = |id: &str, i: usize| -> Option<f64> {
        input.slots.get(i).and_then(|s| s.candidates.iter().find(|c| c.id == id)).map(|c| c.score)
    };
    let out_player =
        |id: &str, i: usize| TeamSheetPlayer { id: id.to_string(), picked_at: picked_of(id), score: score_at(id, i) };

    let mut leaving: Vec<&str> = fm.iter().copied().filter(|id| !ours.contains(id)).collect();
    let fm_set: HashSet<&str> = fm.iter().copied().collect();
    let incoming: Vec<usize> = first
        .iter()
        .enumerate()
        .filter(|(_, p)| p.as_ref().is_some_and(|p| !fm_set.contains(p.id.as_str())))
        .map(|(i, _)| i)
        .collect();
    let mut changes: Vec<TeamSheetChange> = Vec::new();
    let mut paired: HashSet<usize> = HashSet::new();

    // Same position first: the newcomer takes that player's place outright.
    for &i in &incoming {
        let Some(pos) = at(i) else { continue };
        let Some(j) = leaving.iter().position(|id| picked_of(id) == Some(pos)) else { continue };
        changes.push(TeamSheetChange {
            index: Some(i),
            incoming: first[i].clone(),
            out: Some(out_player(leaving[j], i)),
            same_position: true,
        });
        leaving.remove(j);
        paired.insert(i);
    }
    // Then the closest fit left: someone who can play the slot naturally, else anyone.
    for &i in &incoming {
        if paired.contains(&i) {
            continue;
        }
        let j =
            leaving.iter().position(|id| score_at(id, i).is_some()).or(if leaving.is_empty() { None } else { Some(0) });
        changes.push(TeamSheetChange {
            index: Some(i),
            incoming: first[i].clone(),
            out: j.map(|j| out_player(leaving[j], i)),
            same_position: false,
        });
        if let Some(j) = j {
            leaving.remove(j);
        }
    }
    // FM starters left over (this eleven has an empty slot).
    for id in leaving {
        changes.push(TeamSheetChange {
            index: None,
            incoming: None,
            out: Some(TeamSheetPlayer { id: id.to_string(), picked_at: picked_of(id), score: None }),
            same_position: false,
        });
    }
    changes.sort_by_key(|c| c.index.unwrap_or(99));

    let mut moves = Vec::new();
    for (i, p) in first.iter().enumerate() {
        let Some(p) = p else { continue };
        if !fm_set.contains(p.id.as_str()) {
            continue;
        }
        let from = picked_of(&p.id);
        if let (Some(here), Some(f)) = (at(i), from)
            && f != here
        {
            moves.push(TeamSheetMove { index: i, id: p.id.clone(), from });
        }
    }
    (changes, moves)
}
