//! Staff role weights from jamiebolden/fm-scoring (port of staff/staff-roles.ts; `weights/fm27.toml`,
//! `[staff.<role>]`, notes in `weights/fm27_staff.md`): a community FM24 staff rating grid (weights
//! 0-4), relabelled for FM27 and checked against the key attributes FM27 highlights on staff profiles.
//! The general Coach column is split into FM's nine coaching groups (each group's two coaching
//! attributes at 4, plus the coach mentals and Working With Youngsters). Adaptability, Judging Staff
//! Ability and Negotiating have weight 0 in every role.
//!
//! fm-scoring's "Judging Player Ability / Potential" are FM26's Judging Current / Potential Ability
//! (JCA / JPA), and its "People Management" is FM26's Man Management.
//!
//! One change from fm-scoring: the head of youth development's Judging Current Ability is 2, not 4.
//! LightningFlik's reading of the FM24 code (FM-Arena, "Summary of recent findings for optimal play in
//! FM24", page 2 posts #36-40, page 3 posts #41-45) sets the youth intake's staff bonus from the HoYD's
//! Judging Player Potential and Working With Youngsters (plus the youth coaches' Judging Player
//! Potential); Judging Player Ability only makes the intake preview more exact. fmsave's HoYD preset
//! (Working With Youngsters 40, Potential 35, Ability 25) points the same way. This is FM24 code and
//! hasn't been checked on FM27.

use crate::staff::staff_attributes::STAFF_ATTRIBUTES;
use crate::staff::staff_attributes::StaffAttributeKey::{self, *};
use crate::staff::staff_parser::StaffMember;
use crate::util::js_cmp;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StaffRoleGroup {
    Management,
    Coaching,
    #[serde(rename = "Recruitment and analysis")]
    RecruitmentAndAnalysis,
    Medical,
}

impl StaffRoleGroup {
    pub const fn as_str(self) -> &'static str {
        match self {
            StaffRoleGroup::Management => "Management",
            StaffRoleGroup::Coaching => "Coaching",
            StaffRoleGroup::RecruitmentAndAnalysis => "Recruitment and analysis",
            StaffRoleGroup::Medical => "Medical",
        }
    }
}

pub const STAFF_ROLE_GROUPS: [StaffRoleGroup; 4] = [
    StaffRoleGroup::Management,
    StaffRoleGroup::Coaching,
    StaffRoleGroup::RecruitmentAndAnalysis,
    StaffRoleGroup::Medical,
];

#[derive(Debug, PartialEq)]
pub struct StaffRole {
    pub id: &'static str,
    /// fm-scoring's short label.
    pub short: &'static str,
    pub name: &'static str,
    pub group: StaffRoleGroup,
    /// One line on what the role is judged on.
    pub summary: &'static str,
    /// Relative weights (1-4), in fm-scoring's order; the score is the weighted average of the known attributes.
    pub weights: &'static [(StaffAttributeKey, f64)],
}

impl StaffRole {
    pub fn weight(&self, k: StaffAttributeKey) -> Option<f64> {
        self.weights.iter().find(|(key, _)| *key == k).map(|&(_, w)| w)
    }
}

/// A coaching group's weights: its two coaching attributes at 4, then the coach mentals and youngsters.
macro_rules! coach_weights {
    ($a:ident, $b:ident) => {
        &[
            ($a, 4.0),
            ($b, 4.0),
            (Authority, 2.0),
            (Determination, 2.0),
            (Motivating, 2.0),
            (ManManagement, 1.0),
            (WorkingWithYoungsters, 1.0),
        ]
    };
}

pub static STAFF_ROLES: [StaffRole; 17] = [
    StaffRole {
        id: "manager",
        short: "Mgr",
        name: "Manager",
        group: StaffRoleGroup::Management,
        summary: "Judging ability, motivating, people management and tactical knowledge, then the coaching attributes.",
        weights: &[
            (JudgingCurrentAbility, 4.0),
            (Motivating, 4.0),
            (ManManagement, 4.0),
            (TacticalKnowledge, 4.0),
            (Attacking, 3.0),
            (Defending, 3.0),
            (Determination, 3.0),
            (JudgingPotentialAbility, 3.0),
            (Possession, 3.0),
            (TacticalCoaching, 3.0),
            (Technical, 3.0),
            (WorkingWithYoungsters, 1.0),
        ],
    },
    StaffRole {
        id: "assistant-manager",
        short: "AM",
        name: "Assistant manager",
        group: StaffRoleGroup::Management,
        summary: "Judging ability, motivating and people management for reports, team talks and match advice.",
        weights: &[
            (JudgingCurrentAbility, 4.0),
            (Motivating, 4.0),
            (ManManagement, 4.0),
            (Determination, 3.0),
            (JudgingPotentialAbility, 3.0),
            (TacticalKnowledge, 3.0),
            (Attacking, 2.0),
            (Defending, 2.0),
            (Possession, 2.0),
            (TacticalCoaching, 2.0),
            (Technical, 2.0),
            (WorkingWithYoungsters, 1.0),
        ],
    },
    StaffRole {
        id: "director-of-football",
        short: "DoF",
        name: "Director of football",
        group: StaffRoleGroup::Management,
        summary: "Judging ability and potential. Business (also used) is hidden, so it is not scored.",
        weights: &[
            (JudgingCurrentAbility, 4.0),
            (JudgingPotentialAbility, 4.0),
            (ManManagement, 1.0),
            (Determination, 1.0),
            (Motivating, 1.0),
            (TacticalKnowledge, 1.0),
        ],
    },
    StaffRole {
        id: "head-of-youth",
        short: "HoYD",
        name: "Head of youth development",
        group: StaffRoleGroup::Management,
        summary: "Judging potential and working with youngsters set the intake's quality (FM24 code). Judging ability only makes the intake preview more exact. Their hidden Professionalism shifts the intake's: check it by hand.",
        weights: &[
            (JudgingCurrentAbility, 2.0),
            (JudgingPotentialAbility, 4.0),
            (WorkingWithYoungsters, 4.0),
            (Attacking, 1.0),
            (Defending, 1.0),
            (Determination, 1.0),
            (Motivating, 1.0),
            (ManManagement, 1.0),
            (Possession, 1.0),
            (TacticalCoaching, 1.0),
            (Technical, 1.0),
            (Fitness, 1.0),
            (TacticalKnowledge, 1.0),
        ],
    },
    StaffRole {
        id: "coach-attacking-tactical",
        short: "AttTct",
        name: "Coach: attacking tactical",
        group: StaffRoleGroup::Coaching,
        summary: "Trains Composure, Flair and Off The Ball.",
        weights: coach_weights!(Attacking, TacticalCoaching),
    },
    StaffRole {
        id: "coach-attacking-technical",
        short: "AttTec",
        name: "Coach: attacking technical",
        group: StaffRoleGroup::Coaching,
        summary: "Trains Crossing, Finishing and Long Shots.",
        weights: coach_weights!(Attacking, Technical),
    },
    StaffRole {
        id: "coach-defending-tactical",
        short: "DefTct",
        name: "Coach: defending tactical",
        group: StaffRoleGroup::Coaching,
        summary: "Trains Aggression, Concentration and Positioning.",
        weights: coach_weights!(Defending, TacticalCoaching),
    },
    StaffRole {
        id: "coach-defending-technical",
        short: "DefTec",
        name: "Coach: defending technical",
        group: StaffRoleGroup::Coaching,
        summary: "Trains Marking and Tackling.",
        weights: coach_weights!(Defending, Technical),
    },
    StaffRole {
        id: "coach-possession-tactical",
        short: "PosTct",
        name: "Coach: possession tactical",
        group: StaffRoleGroup::Coaching,
        summary: "Trains Anticipation, Decisions, Teamwork and Vision.",
        weights: coach_weights!(Possession, TacticalCoaching),
    },
    StaffRole {
        id: "coach-possession-technical",
        short: "PosTec",
        name: "Coach: possession technical",
        group: StaffRoleGroup::Coaching,
        summary: "Trains Dribbling, First Touch, Heading, Passing and Technique.",
        weights: coach_weights!(Possession, Technical),
    },
    StaffRole {
        id: "coach-goalkeeping",
        short: "GKC",
        name: "Coach: goalkeeping",
        group: StaffRoleGroup::Coaching,
        summary: "Trains every goalkeeping attribute, including the outfield-named ones keepers use.",
        weights: &[
            (Goalkeeping, 4.0),
            (Motivating, 3.0),
            (Authority, 2.0),
            (Determination, 2.0),
            (ManManagement, 2.0),
            (Possession, 2.0),
            (WorkingWithYoungsters, 1.0),
        ],
    },
    StaffRole {
        id: "coach-fitness",
        short: "FitC",
        name: "Coach: fitness",
        group: StaffRoleGroup::Coaching,
        summary: "Trains the physicals and Work Rate, the biggest share of every position's weight.",
        weights: &[
            (Fitness, 4.0),
            (Motivating, 3.0),
            (Authority, 2.0),
            (Determination, 2.0),
            (ManManagement, 2.0),
            (WorkingWithYoungsters, 1.0),
        ],
    },
    StaffRole {
        id: "coach-set-pieces",
        short: "SetC",
        name: "Coach: set pieces",
        group: StaffRoleGroup::Coaching,
        summary: "Trains Corners, Free Kick Taking, Long Throws and Penalty Taking.",
        weights: &[
            (SetPieces, 4.0),
            (Authority, 2.0),
            (Determination, 2.0),
            (Motivating, 2.0),
            (TacticalCoaching, 2.0),
            (ManManagement, 1.0),
            (Technical, 1.0),
            (WorkingWithYoungsters, 1.0),
        ],
    },
    StaffRole {
        id: "scout",
        short: "Scout",
        name: "Scout",
        group: StaffRoleGroup::RecruitmentAndAnalysis,
        summary: "Judging current and potential ability, then tactical knowledge.",
        weights: &[
            (JudgingCurrentAbility, 4.0),
            (JudgingPotentialAbility, 4.0),
            (TacticalKnowledge, 2.0),
            (Determination, 2.0),
        ],
    },
    StaffRole {
        id: "performance-analyst",
        short: "PA",
        name: "Performance analyst",
        group: StaffRoleGroup::RecruitmentAndAnalysis,
        summary: "Analysing data, then judging ability and tactical knowledge.",
        weights: &[(AnalysingData, 4.0), (JudgingCurrentAbility, 3.0), (TacticalKnowledge, 2.0), (Determination, 1.0)],
    },
    StaffRole {
        id: "physio",
        short: "Physio",
        name: "Physio",
        group: StaffRoleGroup::Medical,
        summary: "Physiotherapy, backed by sports science and the mentals.",
        weights: &[
            (Physiotherapy, 4.0),
            (Determination, 2.0),
            (Motivating, 2.0),
            (ManManagement, 2.0),
            (SportsScience, 2.0),
        ],
    },
    StaffRole {
        id: "sports-scientist",
        short: "SpSci",
        name: "Sports scientist",
        group: StaffRoleGroup::Medical,
        summary: "Sports science, backed by fitness, physiotherapy and the mentals.",
        weights: &[
            (SportsScience, 4.0),
            (Determination, 2.0),
            (Fitness, 2.0),
            (Motivating, 2.0),
            (ManManagement, 2.0),
            (Physiotherapy, 2.0),
        ],
    },
];

/// The role with this id (`STAFF_ROLE_BY_ID`).
pub fn staff_role_by_id(id: &str) -> Option<&'static StaffRole> {
    STAFF_ROLES.iter().find(|r| r.id == id)
}

/// Index of a role in [`STAFF_ROLES`].
pub fn staff_role_index(role: &StaffRole) -> usize {
    STAFF_ROLES.iter().position(|r| std::ptr::eq(r, role) || r.id == role.id).unwrap_or(usize::MAX)
}

const OUTFIELD_COACH_GROUPS: &[&str] = &[
    "coach-attacking-tactical",
    "coach-attacking-technical",
    "coach-defending-tactical",
    "coach-defending-technical",
    "coach-possession-tactical",
    "coach-possession-technical",
];

/// FM "Preferred Job" (lowercase) to the fm-scoring roles that cover it. A generic Coach is scored on
/// their best outfield coaching group. Recruitment Analyst has no fm-scoring weights; the Performance
/// Analyst's (Analysing Data plus judging ability) are the nearest.
fn job_roles(job: &str) -> &'static [&'static str] {
    match job {
        "manager" | "head coach" => &["manager"],
        "assistant manager" | "assistant coach" => &["assistant-manager"],
        "director of football" | "technical director" | "sporting director" => &["director-of-football"],
        "head of youth development" => &["head-of-youth"],
        "coach" | "first team coach" | "youth coach" => OUTFIELD_COACH_GROUPS,
        "goalkeeping coach" => &["coach-goalkeeping"],
        "fitness coach" => &["coach-fitness"],
        "set piece coach" => &["coach-set-pieces"],
        "scout" | "chief scout" => &["scout"],
        "performance analyst" | "recruitment analyst" => &["performance-analyst"],
        "physio" | "head physio" | "physiotherapist" => &["physio"],
        "sports scientist" | "head of sports science" => &["sports-scientist"],
        _ => &[],
    }
}

/// fm-scoring roles that cover an FM preferred job; empty when the research has no weights for it.
pub fn roles_for_job(job: &str) -> Vec<&'static StaffRole> {
    job_roles(&job.trim().to_lowercase()).iter().filter_map(|id| staff_role_by_id(id)).collect()
}

/// Attributes the roles weight, in display order, with the highest weight any of them gives.
pub fn weighted_attributes(roles: &[&StaffRole]) -> IndexMap<StaffAttributeKey, f64> {
    let mut out = IndexMap::new();
    for a in &STAFF_ATTRIBUTES {
        let w = roles.iter().map(|r| r.weight(a.key).unwrap_or(0.0)).fold(0.0, f64::max);
        if w > 0.0 {
            out.insert(a.key, w);
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaffRoleScore {
    pub role: &'static StaffRole,
    /// Weighted average on the 1-20 scale.
    pub score: f64,
    /// Share of the role's weight the export had values for (0-1).
    pub coverage: f64,
}

/// Score on one role, or None when none of its attributes are known.
pub fn score_staff_role(s: &StaffMember, role: &'static StaffRole) -> Option<StaffRoleScore> {
    let (mut sum, mut known, mut total) = (0.0, 0.0, 0.0);
    for &(key, w) in role.weights {
        total += w;
        let Some(r) = &s.attributes[key] else { continue };
        sum += r.value * w;
        known += w;
    }
    if known == 0.0 {
        return None;
    }
    Some(StaffRoleScore { role, score: sum / known, coverage: known / total })
}

#[derive(Clone, Debug, PartialEq)]
pub struct StaffScores {
    /// Every role with known attributes, best first.
    pub all: Vec<StaffRoleScore>,
    pub best: Option<StaffRoleScore>,
    /// Best score among the roles covering their FM preferred job.
    pub preferred: Option<StaffRoleScore>,
    pub by_role: HashMap<&'static str, StaffRoleScore>,
}

/// Roles need at least this share of their weight known to count as a "best role" or a backroom pick.
pub const MIN_COVERAGE: f64 = 0.75;

fn pick_best<'a>(scores: impl Iterator<Item = &'a StaffRoleScore> + Clone) -> Option<StaffRoleScore> {
    scores.clone().find(|r| r.coverage >= MIN_COVERAGE).or_else(|| scores.clone().next()).copied()
}

pub fn score_staff(s: &StaffMember) -> StaffScores {
    let mut all: Vec<StaffRoleScore> = Vec::new();
    let mut by_role = HashMap::new();
    for role in &STAFF_ROLES {
        let Some(r) = score_staff_role(s, role) else { continue };
        all.push(r);
        by_role.insert(role.id, r);
    }
    all.sort_by(|a, b| js_cmp(b.score - a.score));
    let job_roles: Vec<&str> = roles_for_job(&s.preferred_job).iter().map(|r| r.id).collect();
    let best = pick_best(all.iter());
    let preferred = pick_best(all.iter().filter(|r| job_roles.contains(&r.role.id)));
    StaffScores { all, best, preferred, by_role }
}
