//! Picking a backroom team (port of staff/backroom.ts): every wanted role filled with the highest total
//! role score, nobody hired twice. Solved exactly as an assignment problem (the Best XI solver with no
//! budget).

use crate::best_xi::solver::{XiCandidate, XiOptions, XiResult, XiSlot, solve_best_xi};
use crate::staff::staff_parser::{StaffMember, is_free_agent};
use crate::staff::staff_roles::{
    MIN_COVERAGE, STAFF_ROLES, StaffRole, StaffRoleGroup, roles_for_job, score_staff_role, staff_role_by_id,
    staff_role_index,
};
use crate::util::{js_cmp, js_round};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// How many of each role to hire, by role id.
pub type BackroomCounts = IndexMap<String, u32>;

#[derive(Clone, Debug, PartialEq)]
pub struct BackroomPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub counts: BackroomCounts,
}

pub const MAX_PER_ROLE: u32 = 10;

/// The manager is left out of every preset: that's you.
pub fn backroom_presets() -> &'static [BackroomPreset] {
    static PRESETS: std::sync::OnceLock<Vec<BackroomPreset>> = std::sync::OnceLock::new();
    PRESETS.get_or_init(|| {
        let counts =
            |pairs: &[(&str, u32)]| -> BackroomCounts { pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect() };
        let coach_groups: Vec<(&str, u32)> =
            STAFF_ROLES.iter().filter(|r| r.group == StaffRoleGroup::Coaching).map(|r| (r.id, 1)).collect();
        let mut full = vec![("assistant-manager", 1), ("director-of-football", 1), ("head-of-youth", 1)];
        full.extend(&coach_groups);
        full.extend([("scout", 3), ("performance-analyst", 1), ("physio", 2), ("sports-scientist", 1)]);
        let mut coaching = vec![("assistant-manager", 1)];
        coaching.extend(&coach_groups);
        vec![
            BackroomPreset { id: "full", name: "Full backroom", counts: counts(&full) },
            BackroomPreset { id: "coaching", name: "Coaching staff", counts: counts(&coaching) },
            BackroomPreset {
                id: "recruitment",
                name: "Recruitment team",
                counts: counts(&[("director-of-football", 1), ("scout", 4), ("performance-analyst", 1)]),
            },
            BackroomPreset {
                id: "medical",
                name: "Medical team",
                counts: counts(&[("physio", 2), ("sports-scientist", 1)]),
            },
        ]
    })
}

/// Stored counts (any JSON) limited to known roles and 0 to MAX_PER_ROLE, without zero entries.
pub fn clean_counts(raw: &Value) -> BackroomCounts {
    let mut out = BackroomCounts::new();
    let Some(obj) = raw.as_object() else { return out };
    for (id, n) in obj {
        let Some(n) = n.as_f64() else { continue };
        if staff_role_by_id(id).is_none() || !n.is_finite() {
            continue;
        }
        let v = js_round(n).clamp(0.0, MAX_PER_ROLE as f64) as u32;
        if v > 0 {
            out.insert(id.clone(), v);
        }
    }
    out
}

/// Typed counts limited to known roles and MAX_PER_ROLE, without zero entries.
pub fn clean_counts_typed(counts: &BackroomCounts) -> BackroomCounts {
    counts
        .iter()
        .filter(|(id, n)| staff_role_by_id(id).is_some() && **n > 0)
        .map(|(id, n)| (id.clone(), (*n).min(MAX_PER_ROLE)))
        .collect()
}

/// The preset these counts match exactly, or None for a custom set-up.
pub fn matching_preset(counts: &BackroomCounts) -> Option<&'static BackroomPreset> {
    let key = |c: &BackroomCounts| {
        let mut entries: Vec<(String, u32)> = clean_counts_typed(c).into_iter().collect();
        entries.sort();
        entries
    };
    let k = key(counts);
    backroom_presets().iter().find(|p| key(&p.counts) == k)
}

/// A staff member pinned to a role (signed, or being negotiated with): kept while the rest is re-picked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackroomLock {
    pub role: String,
    pub id: String,
}

/// Locks limited to known roles that are still wanted, one role per person, and no more per role than
/// the count asks for (earliest locks win).
pub fn clean_locks_typed(locks: &[BackroomLock], counts: &BackroomCounts) -> Vec<BackroomLock> {
    let wanted = clean_counts_typed(counts);
    let mut used: HashSet<&str> = HashSet::new();
    let mut per_role: HashMap<&str, u32> = HashMap::new();
    let mut out = Vec::new();
    for l in locks {
        if used.contains(l.id.as_str()) {
            continue;
        }
        let have = per_role.get(l.role.as_str()).copied().unwrap_or(0);
        if have >= wanted.get(&l.role).copied().unwrap_or(0) {
            continue;
        }
        used.insert(&l.id);
        per_role.insert(&l.role, have + 1);
        out.push(l.clone());
    }
    out
}

/// Stored locks (any JSON): see [`clean_locks_typed`].
pub fn clean_locks(raw: &Value, counts: &BackroomCounts) -> Vec<BackroomLock> {
    let Some(arr) = raw.as_array() else { return Vec::new() };
    let locks: Vec<BackroomLock> = arr
        .iter()
        .filter_map(|l| {
            let role = l.get("role")?.as_str()?;
            let id = l.get("id")?.as_str()?;
            Some(BackroomLock { role: role.into(), id: id.into() })
        })
        .collect();
    clean_locks_typed(&locks, counts)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BackroomOptions {
    pub free_agents_only: bool,
    /// Only consider staff whose FM preferred job is this role (FM staff can turn down other jobs).
    pub preferred_job_only: bool,
    /// Unique ids left out of the pick.
    pub excluded: Vec<String>,
    /// Staff fixed to a role whatever the filters say; the solver only fills the slots left over. Locks
    /// on roles not wanted, past a role's count, or on staff not in the import are ignored.
    pub locked: Vec<BackroomLock>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackroomPick<'a> {
    pub role: &'static StaffRole,
    pub member: &'a StaffMember,
    pub score: f64,
    pub coverage: f64,
    pub locked: bool,
}

/// A role that can't all be filled: how many are wanted (not counting locked staff) and how many staff
/// qualify at all.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShortRole {
    pub role: &'static StaffRole,
    pub wanted: u32,
    pub eligible: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BackroomResult<'a> {
    Empty,
    Ok { picks: Vec<BackroomPick<'a>>, total_score: f64 },
    Short { roles: Vec<ShortRole> },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackroomCandidate<'a> {
    pub member: &'a StaffMember,
    pub score: f64,
    pub coverage: f64,
}

/// Staff who may fill a role, with their score on it.
pub fn backroom_candidates<'a>(
    staff: &'a [StaffMember],
    role: &'static StaffRole,
    opts: &BackroomOptions,
) -> Vec<BackroomCandidate<'a>> {
    let excluded: HashSet<&str> = opts.excluded.iter().map(String::as_str).collect();
    let mut out = Vec::new();
    for member in staff {
        if excluded.contains(member.unique_id.as_str()) {
            continue;
        }
        if opts.free_agents_only && !is_free_agent(member) {
            continue;
        }
        if opts.preferred_job_only && !roles_for_job(&member.preferred_job).iter().any(|r| r.id == role.id) {
            continue;
        }
        let Some(s) = score_staff_role(member, role) else { continue };
        if s.coverage < MIN_COVERAGE {
            continue;
        }
        out.push(BackroomCandidate { member, score: s.score, coverage: s.coverage });
    }
    out
}

/// The backroom with the highest total role score: every wanted role filled, nobody hired twice.
pub fn pick_backroom<'a>(
    staff: &'a [StaffMember],
    counts: &BackroomCounts,
    opts: &BackroomOptions,
) -> BackroomResult<'a> {
    let clean = clean_counts_typed(counts);
    let wanted: Vec<(&'static StaffRole, u32)> =
        STAFF_ROLES.iter().map(|role| (role, clean.get(role.id).copied().unwrap_or(0))).filter(|w| w.1 > 0).collect();
    if wanted.is_empty() {
        return BackroomResult::Empty;
    }

    let mut by_id: HashMap<&str, &StaffMember> = HashMap::new();
    for m in staff {
        by_id.insert(m.unique_id.as_str(), m);
    }

    // Locked staff take their slots first, whatever the filters say.
    let mut locked_picks: Vec<BackroomPick> = Vec::new();
    for l in clean_locks_typed(&opts.locked, &clean) {
        let Some(member) = by_id.get(l.id.as_str()).copied() else { continue };
        let Some(role) = staff_role_by_id(&l.role) else { continue };
        let s = score_staff_role(member, role);
        locked_picks.push(BackroomPick {
            role,
            member,
            score: s.map_or(0.0, |s| s.score),
            coverage: s.map_or(0.0, |s| s.coverage),
            locked: true,
        });
    }
    let locked_per = |id: &str| locked_picks.iter().filter(|p| p.role.id == id).count() as u32;
    let mut cand_opts = opts.clone();
    cand_opts.excluded.extend(locked_picks.iter().map(|p| p.member.unique_id.clone()));

    struct Pool<'a> {
        role: &'static StaffRole,
        n: u32,
        cands: Vec<BackroomCandidate<'a>>,
    }
    let pools: Vec<Pool> = wanted
        .iter()
        .map(|&(role, n)| (role, n.saturating_sub(locked_per(role.id))))
        .filter(|p| p.1 > 0)
        .map(|(role, n)| Pool { role, n, cands: backroom_candidates(staff, role, &cand_opts) })
        .collect();
    let lists: Vec<Vec<XiCandidate>> = pools
        .iter()
        .map(|p| {
            p.cands.iter().map(|c| XiCandidate { id: c.member.unique_id.clone(), score: c.score, cost: 0.0 }).collect()
        })
        .collect();
    let mut coverage: HashMap<(&str, &str), f64> = HashMap::new();
    for p in &pools {
        for c in &p.cands {
            coverage.insert((p.role.id, c.member.unique_id.as_str()), c.coverage);
        }
    }
    let mut slots: Vec<XiSlot> = Vec::new();
    let mut slot_role: Vec<&'static StaffRole> = Vec::new();
    for (p, list) in pools.iter().zip(&lists) {
        for _ in 0..p.n {
            slots.push(XiSlot { key: p.role.id, candidates: list });
            slot_role.push(p.role);
        }
    }

    let mut solved: Vec<BackroomPick> = Vec::new();
    if !slots.is_empty() {
        match solve_best_xi(&slots, &XiOptions::default()) {
            XiResult::Infeasible { unfilled, .. } => {
                let unfilled: HashSet<&str> = unfilled.iter().map(|&i| slot_role[i].id).collect();
                return BackroomResult::Short {
                    roles: pools
                        .iter()
                        .filter(|p| unfilled.contains(p.role.id))
                        .map(|p| ShortRole { role: p.role, wanted: p.n, eligible: p.cands.len() })
                        .collect(),
                };
            }
            XiResult::Ok { picks, .. } => {
                for (i, c) in picks.iter().enumerate() {
                    let role = slot_role[i];
                    let Some(member) = by_id.get(c.id.as_str()).copied() else { continue };
                    solved.push(BackroomPick {
                        role,
                        member,
                        score: c.score,
                        coverage: coverage.get(&(role.id, c.id.as_str())).copied().unwrap_or(1.0),
                        locked: false,
                    });
                }
            }
        }
    }

    let mut picks = locked_picks;
    picks.extend(solved);
    // Within a role, best first.
    picks.sort_by(|a, b| {
        staff_role_index(a.role).cmp(&staff_role_index(b.role)).then_with(|| js_cmp(b.score - a.score))
    });
    let total_score = picks.iter().fold(0.0, |s, p| s + p.score);
    BackroomResult::Ok { picks, total_score }
}
