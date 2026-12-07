//! A per-player development plan: how to get a player to (or as close as possible to) their PA in FM27
//! (port of fm27/development.ts). Built from the evidence in jamiebolden/fm-scoring: harvestgreen22's
//! training test, the fm-scoring author's own FM27 schedule tests, and an FM27 training-code tester's
//! findings quoted there.

use crate::attributes::{AttrMap, AttributeKey};
use crate::fm27::benchmarks::{RoleScore, is_goalkeeper_position};
use crate::fm27::ca_costs::PositionGroup;
use crate::fm27::player_scores::fm27_player_scores;
use crate::fm27::positions::parse_position_groups;
use crate::fm27::potential::growth_rates;
use crate::fm27::training::{
    COACHING_GROUPS, CoachingGroup, CoachingGroupId, DEVELOPMENT_SESSIONS, DevelopmentSessionId, GrowthProfileId,
    development_end_age, group_profile, training_test,
};
use crate::player::Player;
use crate::util::{js_cmp, js_to_fixed};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AdviceTone {
    Positive,
    Info,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AdviceItem {
    pub id: &'static str,
    /// Which wording of the note this is (e.g. gap: gapClose / gapUnlikely / gapLeft), for translating it.
    pub variant: &'static str,
    pub title: String,
    pub detail: String,
    pub tone: AdviceTone,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SessionPick {
    pub id: DevelopmentSessionId,
    pub label: &'static str,
    /// Role-score growth relative to the best of the six development sessions (1 = best).
    pub relative: f64,
    /// Role attributes this session builds more than the average development session does.
    pub builds: Vec<AttributeKey>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoachingShare {
    pub group: &'static CoachingGroup,
    /// Share of the player's remaining role-weighted growth that this coaching group trains.
    pub share: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FocusKind {
    Goalkeeper,
    Quickness,
    Attribute,
    QuicknessFallback,
}

/// The individual focus. `kind` and `attribute` say which advice it is, so the UI can word it in
/// another language; `name` and `reason` are the English.
#[derive(Clone, Debug, PartialEq)]
pub struct Focus {
    pub kind: FocusKind,
    pub attribute: Option<AttributeKey>,
    pub name: String,
    pub reason: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TrainingRoleKind {
    None,
    Defensive,
    Attacking,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrainingRole {
    pub kind: TrainingRoleKind,
    pub name: String,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DevelopmentPlan {
    /// The role the plan develops the player for (best role at PA when known, else best role now).
    pub role: RoleScore,
    pub is_goalkeeper: bool,
    /// Age after which attributes grow little (24 outfield, 27 goalkeepers).
    pub end_age: u16,
    pub seasons_left: u16,
    pub ca_gap: Option<i32>,
    pub focus: Focus,
    pub training_role: TrainingRole,
    /// Development sessions ranked for this player's role (outfield only; keepers weren't tested).
    pub sessions: Option<Vec<SessionPick>>,
    pub coaching: Vec<CoachingShare>,
    pub items: Vec<AdviceItem>,
}

/// English attribute name as the advice writes it ("Rushing Out (Tendency)", "Teamwork").
pub fn attribute_label(k: AttributeKey) -> String {
    use AttributeKey::*;
    let fixed = match k {
        FirstTouch => "First Touch",
        OffTheBall => "Off The Ball",
        TeamWork => "Teamwork",
        WorkRate => "Work Rate",
        JumpingReach => "Jumping Reach",
        AerialReach => "Aerial Reach",
        CommandOfArea => "Command Of Area",
        OneOnOnes => "One On Ones",
        LongShots => "Long Shots",
        LongThrows => "Long Throws",
        NaturalFitness => "Natural Fitness",
        FreeKickTaking => "Free Kick Taking",
        PenaltyTaking => "Penalty Taking",
        RushingOutTendency => "Rushing Out (Tendency)",
        _ => {
            let s = k.as_str();
            let mut out = String::with_capacity(s.len());
            let mut chars = s.chars();
            if let Some(c) = chars.next() {
                out.extend(c.to_uppercase());
            }
            out.extend(chars);
            return out;
        }
    };
    fixed.to_string()
}

/// Pace and Acceleration are among the heaviest weights of every outfield role.
const QUICKNESS_KEYS: [AttributeKey; 2] = [AttributeKey::Pace, AttributeKey::Acceleration];
const QUICKNESS_DONE: u8 = 18;

fn rank_sessions(
    attrs: &AttrMap<u8>,
    weights: &[(AttributeKey, f64)],
    phys_scale: impl Fn(AttributeKey) -> f64,
) -> Vec<SessionPick> {
    let total = weights.iter().fold(0.0, |a, &(_, w)| a + w);
    let growth_of =
        |id: DevelopmentSessionId, k: AttributeKey| training_test(id.row()).growth()[k].max(0.0) * phys_scale(k);
    let room = |k: AttributeKey| ((20.0 - attrs[k] as f64).max(0.0) / 12.0).min(1.0);
    let mean = |k: AttributeKey| {
        DEVELOPMENT_SESSIONS.iter().fold(0.0, |a, id| a + growth_of(*id, k)) / DEVELOPMENT_SESSIONS.len() as f64
    };

    let scored: Vec<(DevelopmentSessionId, &'static str, f64, Vec<AttributeKey>)> = DEVELOPMENT_SESSIONS
        .iter()
        .map(|&id| {
            let gain = weights.iter().fold(0.0, |a, &(k, w)| a + (w * growth_of(id, k) * room(k)) / total);
            // What this session adds over the average development session, for this player's role. Pace
            // and Acceleration are left out: their growth comes from the Quickness focus every tested
            // session used.
            let mut builds: Vec<(AttributeKey, f64)> = weights
                .iter()
                .filter(|(k, _)| !QUICKNESS_KEYS.contains(k))
                .map(|&(k, w)| (k, w * (growth_of(id, k) - mean(k)) * room(k)))
                .filter(|x| x.1 > 0.05)
                .collect();
            builds.sort_by(|a, b| js_cmp(b.1 - a.1));
            let builds = builds.into_iter().take(3).map(|x| x.0).collect();
            (id, training_test(id.row()).label, gain, builds)
        })
        .collect();
    let best = scored.iter().fold(f64::NEG_INFINITY, |m, s| m.max(s.2));
    let mut out: Vec<SessionPick> = scored
        .into_iter()
        .map(|(id, label, gain, builds)| SessionPick {
            id,
            label,
            builds,
            relative: if best > 0.0 { gain / best } else { 0.0 },
        })
        .collect();
    out.sort_by(|a, b| js_cmp(b.relative - a.relative));
    out
}

pub fn development_plan(player: &Player) -> DevelopmentPlan {
    let raw = &player.raw;
    let attrs = &raw.attrs;
    let scores = fm27_player_scores(player);
    let is_goalkeeper = is_goalkeeper_position(&raw.position);
    let role = scores.best_potential.unwrap_or(scores.best);
    let weights = role.role.def().weights;
    let end_age = development_end_age(is_goalkeeper);
    let seasons_left = (end_age as i32 - raw.age as i32).max(0) as u16;
    let ca_gap = match (raw.current_ability, raw.potential_ability) {
        (Some(ca), Some(pa)) => Some((pa as i32 - ca as i32).max(0)),
        _ => None,
    };

    let mut groups: Vec<PositionGroup> = parse_position_groups(&raw.position);
    if groups.is_empty() {
        groups = vec![if is_goalkeeper { PositionGroup::GK } else { PositionGroup::CM }];
    }
    let rates = growth_rates(&groups, raw.age as f64);
    let young_rates = growth_rates(&groups, 18.0);
    let phys_scale = |k: AttributeKey| if young_rates[k] > 0.0 { rates[k] / young_rates[k] } else { 1.0 };

    // What is left to gain, weighted by the role: the projection when it moves anything, else the room
    // below 20 times the growth rate (where training would send the player's growth).
    let by_rate = |k: AttributeKey| rates[k] * (20.0 - attrs[k] as f64).max(0.0);
    let by_projection = |k: AttributeKey| match &player.potential {
        Some(p) => (p.attributes[k] as f64 - attrs[k] as f64).max(0.0),
        None => 0.0,
    };
    let projected = weights.iter().any(|&(k, _)| by_projection(k) > 0.0);
    let weighted: Vec<(AttributeKey, f64)> =
        weights.iter().map(|&(k, w)| (k, w * if projected { by_projection(k) } else { by_rate(k) })).collect();
    let weighted_total = weighted.iter().fold(0.0, |a, x| a + x.1);

    // Coaching: which coaches train the growth that matters for this role.
    let mut coaching: Vec<CoachingShare> = Vec::new();
    if weighted_total > 0.0 {
        for group in COACHING_GROUPS.iter().filter(|g| {
            if is_goalkeeper {
                g.id == CoachingGroupId::Goalkeeping || g.id == CoachingGroupId::Fitness
            } else {
                g.id != CoachingGroupId::Goalkeeping
            }
        }) {
            let share =
                weighted.iter().filter(|x| group.keys.contains(&x.0)).fold(0.0, |a, x| a + x.1) / weighted_total;
            if share >= 0.05 {
                coaching.push(CoachingShare { group, share });
            }
        }
        coaching.sort_by(|a, b| js_cmp(b.share - a.share));
    }

    // Individual focus.
    let focus = if is_goalkeeper {
        Focus {
            kind: FocusKind::Goalkeeper,
            attribute: None,
            name: "Reflexes / Anticipation / Positioning / Agility".into(),
            reason: "Agility and Reflexes carry the most weight for keepers. An FM27 training-code tester found this combined focus the best for keepers prioritising them.".into(),
        }
    } else if QUICKNESS_KEYS.iter().any(|&k| attrs[k] < QUICKNESS_DONE) {
        Focus {
            kind: FocusKind::Quickness,
            attribute: None,
            name: "Quickness".into(),
            reason: format!(
                "Pace and Acceleration are among the heaviest weights in every outfield role. In harvestgreen22's test the focus took them from about +1.6 to +2.7 a season. Current Pace {}, Acceleration {}.",
                attrs[AttributeKey::Pace],
                attrs[AttributeKey::Acceleration]
            ),
        }
    } else {
        let mut candidates: Vec<(AttributeKey, f64)> =
            weighted.iter().copied().filter(|x| !QUICKNESS_KEYS.contains(&x.0) && rates[x.0] > 0.0).collect();
        candidates.sort_by(|a, b| js_cmp(b.1 - a.1));
        match candidates.first() {
            Some(&(k, _)) => Focus {
                kind: FocusKind::Attribute,
                attribute: Some(k),
                name: attribute_label(k),
                reason: format!(
                    "Pace and Acceleration are already {} and {}, so Quickness has little left to add. {} is where the {} score has the most to gain.",
                    attrs[AttributeKey::Pace],
                    attrs[AttributeKey::Acceleration],
                    attribute_label(k),
                    role.role
                ),
            },
            None => Focus {
                kind: FocusKind::QuicknessFallback,
                attribute: None,
                name: "Quickness".into(),
                reason: "Pace and Acceleration are among the heaviest weights in every outfield role.".into(),
            },
        }
    };

    // Training role.
    let defensive = groups.iter().any(|&g| group_profile(g) == Some(GrowthProfileId::Defensive));
    let training_role = if is_goalkeeper {
        TrainingRole {
            kind: TrainingRoleKind::None,
            name: "Leave both training roles unassigned".into(),
            reason: "An FM27 training-code tester got the most growth for keepers with no role and the combined focus above.".into(),
        }
    } else {
        TrainingRole {
            kind: if defensive { TrainingRoleKind::Defensive } else { TrainingRoleKind::Attacking },
            name: format!(
                "{} out of possession, nothing in possession",
                if defensive { "Defensive Midfielder" } else { "Attacking Midfielder" }
            ),
            reason: "An FM27 training-code tester got the strongest CA growth for young outfielders from an out-of-possession role alone, with Quickness: Defensive Midfielder for defenders, wing-backs and DMs, Attacking Midfielder for everyone else. Anticipation grew most. This comes from one tester's controlled runs.".into(),
        }
    };

    let sessions = if is_goalkeeper { None } else { Some(rank_sessions(attrs, weights, phys_scale)) };

    // Notes, most important first.
    let mut items: Vec<AdviceItem> = Vec::new();
    let item = |id, variant, tone, title: String, detail: String| AdviceItem { id, variant, title, detail, tone };

    if let Some(bp) = scores.best_potential
        && bp.role != scores.best.role
    {
        items.push(item(
            "role",
            "role",
            AdviceTone::Info,
            format!("Develop as a {}", bp.role),
            format!(
                "Best role today is {} ({}), but the attributes at PA fit a {} better ({}).",
                scores.best.role,
                js_to_fixed(scores.best.score, 1),
                bp.role,
                js_to_fixed(bp.score, 1)
            ),
        ));
    }

    let ca = raw.current_ability.map(|v| v.to_string()).unwrap_or_default();
    let pa = raw.potential_ability.map(|v| v.to_string()).unwrap_or_default();
    if let Some(gap) = ca_gap {
        if gap <= 5 {
            items.push(item(
                "gap",
                "gapClose",
                AdviceTone::Info,
                "Close to the ceiling".into(),
                format!("Only {gap} CA between CA {ca} and PA {pa}. Training now mostly decides where the CA goes, not how much there is, so point it at the attributes the role needs."),
            ));
        } else if seasons_left <= 1 && gap >= 15 {
            items.push(item(
                "gap",
                "gapUnlikely",
                AdviceTone::Warning,
                "Unlikely to reach PA".into(),
                format!(
                    "{gap} CA still to come at age {}, and attributes grow little after {end_age}. Value the player closer to current ability.",
                    raw.age
                ),
            ));
        } else {
            items.push(item(
                "gap",
                "gapLeft",
                AdviceTone::Positive,
                format!("{gap} CA left to grow into"),
                format!(
                    "CA {ca} toward PA {pa}, with about {seasons_left} season{} of real development left (growth slows sharply after {end_age}{}).",
                    if seasons_left == 1 { "" } else { "s" },
                    if is_goalkeeper { " for keepers" } else { "" }
                ),
            ));
        }
    }

    if raw.age <= 18 {
        items.push(item(
            "minutes",
            "minutesPeak",
            AdviceTone::Info,
            "Peak development years".into(),
            "16 to 18 is when attributes grow fastest. Minutes and the quality of the opponents both feed CA growth, so senior or loan minutes beat youth football once the player can hold a place. For the U18s, fm-scoring's author uses the minimal schedule (no tactical sessions).".into(),
        ));
    } else if raw.age < end_age {
        items.push(item(
            "minutes",
            "minutesSenior",
            AdviceTone::Info,
            "Needs senior minutes".into(),
            "Minutes played and the quality of the opponents drive how much CA a player gains. If there's no starting place for them at your club, loan them to the strongest club that will start them.".into(),
        ));
    } else {
        items.push(item(
            "minutes",
            "minutesPast",
            AdviceTone::Info,
            "Past the development window".into(),
            format!(
                "Attributes grow little after {end_age}. Training from here mostly reshapes what is already there."
            ),
        ));
    }

    if let Some(prof) = raw.professionalism {
        if prof >= 15 {
            items.push(item(
                "prof",
                "profHigh",
                AdviceTone::Positive,
                format!("Professionalism {prof}"),
                "fm-scoring's notes point to Professionalism as the hidden attribute that matters most for growth. This level helps a player get the most out of their PA.".into(),
            ));
        } else {
            items.push(item(
                "prof",
                "profLow",
                if prof < 10 { AdviceTone::Warning } else { AdviceTone::Info },
                format!("{} Professionalism ({prof})", if prof < 10 { "Low" } else { "Average" }),
                "fm-scoring's notes point to Professionalism as the hidden attribute that matters most for growth. Mentoring is how FM changes personality: put the player in a mentoring group with senior players high in Professionalism (fm-scoring includes a mentors player search filter).".into(),
            ));
        }
    } else if attrs[AttributeKey::Determination] < 10 {
        items.push(item(
            "det",
            "det",
            AdviceTone::Warning,
            format!("Determination {}", attrs[AttributeKey::Determination]),
            "Training never moves Determination. Mentoring is the way to change personality. Export with the Hidden Attributes view to see Professionalism.".into(),
        ));
    }

    items.push(item(
        "schedule",
        "schedule",
        AdviceTone::Info,
        "Put the development sessions on one day".into(),
        "Only Possession, Attacking and Defensive Ball Work, Conditioning, Heavy Conditioning and Individual Development grow attributes. Every other session grew CA no more than resting, and repeating a session adds little. One tester packed the development sessions into one day to keep full Rest days, which have no training-injury checks. That cut training-injury risk from 13.8% to 4.0% with almost the same growth.".into(),
    ));

    DevelopmentPlan {
        role,
        is_goalkeeper,
        end_age,
        seasons_left,
        ca_gap,
        focus,
        training_role,
        sessions,
        coaching,
        items,
    }
}
