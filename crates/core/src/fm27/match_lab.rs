//! The source numbers behind the FM27 role weights, and the rule that turns them into whole-number
//! weights (port of fm27/match-lab.ts). `benchmarks.rs` holds the resulting weights as literals; the
//! tests recompute them from this file, so a change to either side has to be made on purpose.
//!
//! Source: FM Match Lab, Study 13b, "what is an attribute worth in each position? Random configurations"
//! (caiograco289/Fm-Match-Lab, docs/studies/13b-value-by-position-random.md, Gegenpress run, 50,000
//! matches, committed 14 November 2026). Every attribute of every starter moves by +-5 at random in each
//! match, and one regression estimates each attribute in each position. Values are per season (38 games)
//! for +1 level in ONE player of the position. `*` in the study (|t| > 2 in both random halves, same
//! sign) is `confirmed` here. Every other outfield attribute is "within +-0.04 in every position and
//! mostly within +-0.02" (typical 95% margin +-0.03), so the rule would drop them anyway.

use crate::attributes::AttributeKey::{self, *};
use crate::util::js_round;
use crate::weights::AttributeWeights;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MatchLabPosition {
    ST,
    AM,
    DM,
    FB,
    CB,
}

pub const MATCH_LAB_POSITIONS: [MatchLabPosition; 5] =
    [MatchLabPosition::ST, MatchLabPosition::AM, MatchLabPosition::DM, MatchLabPosition::FB, MatchLabPosition::CB];

/// One study cell: the value per season per level, and whether the study marks it confirmed (*).
pub type Cell = (f64, bool);
/// Cells in ST, AM, DM, FB, CB order.
pub type PositionRow = [Cell; 5];

/// 13b "Expected points by position": xPts per season, +1 level in one player.
pub const XPTS_BY_POSITION: [(AttributeKey, PositionRow); 10] = [
    //                ST            AM             DM             FB             CB
    (Acceleration, [(0.2, true), (0.15, true), (0.15, true), (0.17, true), (0.2, true)]),
    (Pace, [(0.21, true), (0.17, true), (0.12, true), (0.17, true), (0.13, true)]),
    (JumpingReach, [(0.19, true), (0.1, true), (0.06, false), (0.08, true), (0.32, true)]),
    (Stamina, [(0.07, true), (0.1, true), (0.09, true), (0.1, true), (0.08, true)]),
    (Anticipation, [(0.1, true), (0.07, true), (0.07, true), (0.07, true), (0.1, true)]),
    (Balance, [(0.09, true), (0.03, false), (0.04, false), (0.06, true), (0.1, true)]),
    (Dribbling, [(0.05, true), (0.07, true), (0.02, false), (0.08, true), (0.03, false)]),
    (Concentration, [(0.06, true), (0.03, false), (0.02, false), (0.07, true), (0.05, true)]),
    (Vision, [(0.02, false), (0.01, false), (0.05, true), (0.0, false), (0.03, false)]),
    (Strength, [(0.03, false), (0.02, false), (0.04, false), (0.02, false), (0.04, false)]),
];

/// 13b "Goal difference": goals for minus against per season, +1 level in one player. Only used for
/// the two attributes the study confirms on goal difference but not on expected points.
pub const GOAL_DIFF_BY_POSITION: [(AttributeKey, PositionRow); 2] = [
    (Strength, [(0.16, true), (0.14, true), (0.15, true), (0.09, false), (0.17, true)]),
    (Finishing, [(0.21, true), (0.06, false), (0.04, false), (0.0, false), (0.04, false)]),
];

/// 13b: "points follow the same pattern (about 0.6 points per goal)".
pub const POINTS_PER_GOAL: f64 = 0.6;

/// 13b "The goalkeeper": (points per season for +1 level, t). The keeper's shot-stopping changes goals,
/// not chances, so points (not xPts) is the measure.
pub const GK_POINTS: [(AttributeKey, f64, f64); 9] = [
    (Agility, 0.58, 13.5),
    (Reflexes, 0.5, 11.6),
    (AerialReach, 0.16, 2.5),
    (Acceleration, 0.16, 3.7),
    (Determination, 0.12, 2.8),
    (Handling, 0.05, 1.2),
    (Concentration, 0.07, 1.0),
    (Positioning, 0.05, 1.0),
    (OneOnOnes, 0.06, 1.0),
];

/// Drop cells below this (the study's own "above +-0.04" line).
pub const MIN_VALUE: f64 = 0.04;
/// The top attribute of each position gets this weight.
pub const TOP_WEIGHT: f64 = 10.0;
/// Goalkeeper cells need at least this |t|.
pub const GK_MIN_T: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MatchLabValue {
    pub key: AttributeKey,
    pub value: f64,
    pub confirmed: bool,
}

/// The value each attribute has for an outfield position, before the cut-offs: xPts per season, except
/// Strength and Finishing, which use goal difference x 0.6 points per goal.
pub fn match_lab_values(pos: MatchLabPosition) -> Vec<MatchLabValue> {
    let p = pos as usize;
    let mut out = Vec::new();
    for (key, row) in XPTS_BY_POSITION {
        if GOAL_DIFF_BY_POSITION.iter().any(|(k, _)| *k == key) {
            continue;
        }
        out.push(MatchLabValue { key, value: row[p].0, confirmed: row[p].1 });
    }
    for (key, row) in GOAL_DIFF_BY_POSITION {
        out.push(MatchLabValue { key, value: row[p].0 * POINTS_PER_GOAL, confirmed: row[p].1 });
    }
    out
}

/// Scale so the top value is TOP_WEIGHT, round half up, drop zeros.
fn to_weights(values: &[(AttributeKey, f64)]) -> AttributeWeights {
    let top = values.iter().fold(f64::NEG_INFINITY, |m, v| m.max(v.1));
    let mut weights = AttributeWeights::new();
    for &(key, value) in values {
        // The small epsilon keeps a cell such as 0.08 / 0.32 x 10 = 2.5 rounding up despite floating point.
        let w = js_round((value / top) * TOP_WEIGHT + 1e-9);
        if w > 0.0 {
            weights.set(key, w);
        }
    }
    weights
}

/// The rule, for an outfield position: keep confirmed cells worth at least 0.04, scale the top to 10,
/// round half up, drop zeros.
pub fn derive_outfield_weights(pos: MatchLabPosition) -> AttributeWeights {
    let kept: Vec<(AttributeKey, f64)> = match_lab_values(pos)
        .into_iter()
        .filter(|v| v.confirmed && v.value >= MIN_VALUE - 1e-9)
        .map(|v| (v.key, v.value))
        .collect();
    to_weights(&kept)
}

/// The goalkeeper: points per season per level, kept when |t| > 2 and value >= 0.04, top = 10, round half up.
pub fn derive_goalkeeper_weights() -> AttributeWeights {
    let kept: Vec<(AttributeKey, f64)> = GK_POINTS
        .iter()
        .filter(|(_, points, t)| t.abs() > GK_MIN_T && *points >= MIN_VALUE - 1e-9)
        .map(|&(k, v, _)| (k, v))
        .collect();
    to_weights(&kept)
}
