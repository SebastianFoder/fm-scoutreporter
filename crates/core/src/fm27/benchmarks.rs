//! FM27 benchmark role weights and age benchmarks (port of fm27/benchmarks.ts).
//!
//! FM27 role weights from FM Match Lab Study 13b (caiograco289/Fm-Match-Lab, "what is an attribute worth
//! in each position?", 50,000 matches with every starter's attributes moved +-5 at random, one regression
//! per position). Role score = sum(attribute x weight) / sum(weight), on FM's 1-20 scale (linear weighting).
//!
//! Rule (recomputed from the study's numbers in `match_lab.rs` by the tests):
//! 1. value = expected points per season for +1 level in one player of the position; Strength and
//!    Finishing, which 13b confirms on goal difference but not on expected points, use goal difference
//!    x 0.6 points per goal; the keeper uses points (his shot-stopping changes goals, not xG);
//! 2. keep cells the study confirms (|t| > 2 in both random halves; for the keeper, |t| > 2) worth at
//!    least 0.04;
//! 3. scale each position so its top attribute = 10, round half up.
//!
//! Study positions map to roles: CB to CB, FB to WB, DM to DM, AM to 10, ST to 9, GK to GK.
//!
//! Source values per season per level (13b; * = goal difference x 0.6; the keeper in points):
//! ```text
//!          Acc   Pace  JumpR Stam  Antic Bal   Drib  Conc  Vision Str*  Fin*
//!   ST     .20   .21   .19   .07   .10   .09   .05   .06   .02    .10   .13
//!   AM     .15   .17   .10   .10   .07  (.03)  .07  (.03) (.01)   .08  (.04)
//!   DM     .15   .12  (.06)  .09   .07  (.04) (.02) (.02)  .05    .09  (.02)
//!   FB     .17   .17   .08   .10   .07   .06   .08   .07  (.00)  (.05) (.00)
//!   CB     .20   .13   .32   .08   .10   .10  (.03)  .05  (.03)   .10  (.02)
//!   GK     Agility .58, Reflexes .50, Aerial Reach .16, Acceleration .16, Determination .12 (t 2.8);
//!          Handling, Concentration, Positioning, One on Ones under t 2.
//! ```
//! Brackets: dropped (not confirmed or under 0.04). Every other outfield attribute is within +-0.04 in
//! every position in the study, so no role weights it.
//!
//! Strength keeps its goal-difference value because 13b measures it, not because of a known
//! conversion mechanism (the study's author has withdrawn the larger "+0.5 goals a game above xG"
//! claim; see the TypeScript header for the full discussion). Caveats: the weights come from the
//! Gegenpress run; other tactics rank attributes nearly the same except Pace, Stamina and Agility,
//! so one weight set serves every formation. Up to v1.23 the app used jamiebolden/fm-scoring's
//! weights instead (`fm_scoring_weights.rs`).

use crate::attributes::AttributeKey::*;
use crate::attributes::{AttrMap, AttributeKey};
use crate::weights::{AttributeWeights, BuiltIn, WeightEmphasis, WeightProfile};
use serde::{Deserialize, Serialize};

/// The six FM27 benchmark roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Fm27Role {
    CB,
    WB,
    DM,
    #[serde(rename = "10")]
    Ten,
    #[serde(rename = "9")]
    Nine,
    GK,
}

impl Fm27Role {
    /// "CB", "WB", "DM", "10", "9" or "GK".
    pub const fn as_str(self) -> &'static str {
        match self {
            Fm27Role::CB => "CB",
            Fm27Role::WB => "WB",
            Fm27Role::DM => "DM",
            Fm27Role::Ten => "10",
            Fm27Role::Nine => "9",
            Fm27Role::GK => "GK",
        }
    }

    pub fn def(self) -> &'static Fm27RoleDef {
        FM27_ROLES.iter().find(|r| r.role == self).expect("every role has a definition")
    }
}

impl std::fmt::Display for Fm27Role {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug)]
pub struct Fm27RoleDef {
    pub role: Fm27Role,
    pub profile_id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// Weights in declaration order.
    pub weights: &'static [(AttributeKey, f64)],
}

impl Fm27RoleDef {
    pub fn weights(&self) -> AttributeWeights {
        AttributeWeights::from_pairs(self.weights)
    }

    /// The weight of `k` in this role, if it has one.
    pub fn weight(&self, k: AttributeKey) -> Option<f64> {
        self.weights.iter().find(|(key, _)| *key == k).map(|&(_, w)| w)
    }
}

pub static FM27_ROLES: [Fm27RoleDef; 6] = [
    Fm27RoleDef {
        role: Fm27Role::CB,
        profile_id: "fm27-cb",
        name: "FM27 · Centre-back",
        description: "FM Match Lab FM27 benchmark (Study 13b): centre-backs",
        weights: &[
            (JumpingReach, 10.0),
            (Acceleration, 6.0),
            (Pace, 4.0),
            (Anticipation, 3.0),
            (Balance, 3.0),
            (Stamina, 3.0),
            (Strength, 3.0),
            (Concentration, 2.0),
        ],
    },
    Fm27RoleDef {
        role: Fm27Role::WB,
        profile_id: "fm27-wb",
        name: "FM27 · Full-back / Wing-back",
        description: "FM Match Lab FM27 benchmark (Study 13b): full-backs and wing-backs",
        weights: &[
            (Acceleration, 10.0),
            (Pace, 10.0),
            (Stamina, 6.0),
            (Dribbling, 5.0),
            (JumpingReach, 5.0),
            (Anticipation, 4.0),
            (Balance, 4.0),
            (Concentration, 4.0),
        ],
    },
    Fm27RoleDef {
        role: Fm27Role::DM,
        profile_id: "fm27-dm",
        name: "FM27 · Defensive / Central midfielder",
        description: "FM Match Lab FM27 benchmark (Study 13b): defensive midfielders, also used for central midfielders",
        weights: &[
            (Acceleration, 10.0),
            (Pace, 8.0),
            (Stamina, 6.0),
            (Strength, 6.0),
            (Anticipation, 5.0),
            (Vision, 3.0),
        ],
    },
    Fm27RoleDef {
        role: Fm27Role::Ten,
        profile_id: "fm27-10",
        name: "FM27 · Attacker / Winger (10)",
        description: "FM Match Lab FM27 benchmark (Study 13b): attacking midfielders and wingers",
        weights: &[
            (Pace, 10.0),
            (Acceleration, 9.0),
            (JumpingReach, 6.0),
            (Stamina, 6.0),
            (Strength, 5.0),
            (Anticipation, 4.0),
            (Dribbling, 4.0),
        ],
    },
    Fm27RoleDef {
        role: Fm27Role::Nine,
        profile_id: "fm27-9",
        name: "FM27 · Striker (9)",
        description: "FM Match Lab FM27 benchmark (Study 13b): strikers",
        weights: &[
            (Acceleration, 10.0),
            (Pace, 10.0),
            (JumpingReach, 9.0),
            (Finishing, 6.0),
            (Anticipation, 5.0),
            (Strength, 5.0),
            (Balance, 4.0),
            (Concentration, 3.0),
            (Stamina, 3.0),
            (Dribbling, 2.0),
        ],
    },
    Fm27RoleDef {
        role: Fm27Role::GK,
        profile_id: "fm27-gk",
        name: "FM27 · Goalkeeper",
        description: "FM Match Lab FM27 benchmark (Study 13b): goalkeepers",
        weights: &[(Agility, 10.0), (Reflexes, 9.0), (Acceleration, 3.0), (AerialReach, 3.0), (Determination, 2.0)],
    },
];

/// The five outfield roles, in FM27_ROLES order.
pub fn outfield_roles() -> &'static [Fm27RoleDef] {
    &FM27_ROLES[..5]
}

pub fn gk_role() -> &'static Fm27RoleDef {
    &FM27_ROLES[5]
}

/// The six benchmark roles as weight profiles (emphasis 1, `builtIn: "fm27"`).
pub fn fm27_benchmark_profiles() -> Vec<WeightProfile> {
    FM27_ROLES
        .iter()
        .map(|r| WeightProfile {
            id: r.profile_id.into(),
            name: r.name.into(),
            description: Some(r.description.into()),
            weights: r.weights(),
            emphasis: Some(WeightEmphasis::Linear),
            built_in: Some(BuiltIn::Fm27),
            extra: Default::default(),
        })
        .collect()
}

/// Expected best-role score by age 15 to 24 (fm-scoring `[age_benchmark]`). 100% "vs Age" means the
/// player is on track to be a high-end Championship / low-end Premier League player in their prime once
/// fully developed. Ages outside the table use the nearest end. fm-scoring calibrated it on its own role
/// weights; with the Match Lab weights a player's best role scores about 0.5 higher for outfielders and
/// 0.9 for keepers, so vs Age reads a few percent high until the table is recalibrated.
pub const AGE_BENCHMARK: [(u16, f64); 10] = [
    (15, 10.3),
    (16, 10.9),
    (17, 11.5),
    (18, 12.2),
    (19, 12.6),
    (20, 12.9),
    (21, 13.2),
    (22, 13.4),
    (23, 13.7),
    (24, 13.8),
];

/// The fully developed (24+) benchmark: what a prime high-end Championship / low-end PL player scores.
pub const PRIME_BENCHMARK: f64 = 13.8;

/// Benchmark for an age (0 or unknown reads as the youngest).
pub fn age_benchmark(age: f64) -> f64 {
    let min = 15.0;
    let max = 24.0;
    let a = if age == 0.0 || age.is_nan() { min } else { age };
    let a = crate::util::js_round(a).clamp(min, max);
    AGE_BENCHMARK[(a - min) as usize].1
}

/// Linear weighted average on the 1-20 scale; attributes not weighted are ignored. `emphasis` is the
/// power each weight is raised to (1 or 2).
#[inline]
pub fn weighted_average(get: impl Fn(AttributeKey) -> f64, weights: &[(AttributeKey, f64)], emphasis: i32) -> f64 {
    let mut sum = 0.0;
    let mut total = 0.0;
    for &(key, w) in weights {
        if w <= 0.0 {
            continue;
        }
        let w_eff = if emphasis == 1 { w } else { w.powi(emphasis) };
        sum += get(key) * w_eff;
        total += w_eff;
    }
    if total == 0.0 { 0.0 } else { sum / total }
}

/// [`weighted_average`] over an attribute array.
#[inline]
pub fn weighted_average_of(attrs: &AttrMap<u8>, weights: &[(AttributeKey, f64)], emphasis: i32) -> f64 {
    weighted_average(|k| attrs[k] as f64, weights, emphasis)
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct RoleScore {
    pub role: Fm27Role,
    pub name: &'static str,
    pub score: f64,
}

/// Up to five role scores without a heap allocation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoleScores {
    items: [RoleScore; 5],
    len: u8,
}

impl RoleScores {
    pub fn as_slice(&self) -> &[RoleScore] {
        &self.items[..self.len as usize]
    }

    /// The highest score (the first on a tie).
    pub fn best(&self) -> RoleScore {
        let s = self.as_slice();
        s.iter().skip(1).fold(s[0], |best, r| if r.score > best.score { *r } else { best })
    }
}

impl std::ops::Deref for RoleScores {
    type Target = [RoleScore];
    fn deref(&self) -> &[RoleScore] {
        self.as_slice()
    }
}

/// Score every FM27 role that fits the player (keepers only as GK, outfielders on the five outfield roles).
pub fn fm27_role_scores(get: impl Fn(AttributeKey) -> f64, is_goalkeeper: bool) -> RoleScores {
    let roles: &[Fm27RoleDef] = if is_goalkeeper { std::slice::from_ref(gk_role()) } else { outfield_roles() };
    let empty = RoleScore { role: Fm27Role::GK, name: "", score: 0.0 };
    let mut items = [empty; 5];
    for (i, r) in roles.iter().enumerate() {
        items[i] = RoleScore { role: r.role, name: r.name, score: weighted_average(&get, r.weights, 1) };
    }
    RoleScores { items, len: roles.len() as u8 }
}

pub fn best_fm27_role(get: impl Fn(AttributeKey) -> f64, is_goalkeeper: bool) -> RoleScore {
    fm27_role_scores(get, is_goalkeeper).best()
}

/// `/\bGK\b/i`: the position string names a goalkeeper.
pub fn is_goalkeeper_position(position: &str) -> bool {
    let b = position.as_bytes();
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    (0..b.len().saturating_sub(1)).any(|i| {
        b[i].eq_ignore_ascii_case(&b'g')
            && b[i + 1].eq_ignore_ascii_case(&b'k')
            && (i == 0 || !word(b[i - 1]))
            && (i + 2 == b.len() || !word(b[i + 2]))
    })
}
