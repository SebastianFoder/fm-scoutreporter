//! FM27 training evidence collected in jamiebolden/fm-scoring (`docs/`) (port of fm27/training.ts).
//!
//! Attribute growth per session comes from harvestgreen22's FM27 training test (FM-Arena), kept in
//! fm-scoring as `Training excel.xlsx`: an 18-year-old outfielder with every attribute at 8, PA 150,
//! Professionalism and Ambition 12, coaches at 16 and training facilities at 20, played 100 matches over
//! one season. Values are the average attribute change at the end of that season, over 20 to 30 runs.
//! Every row except `NoTraining` used the Quickness individual focus. Goalkeepers were not tested.

use crate::attributes::AttrMap;
use crate::attributes::AttributeKey::{self, *};
use crate::fm27::ca_costs::PositionGroup;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// The six sessions that grow attributes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DevelopmentSessionId {
    Conditioning,
    HeavyConditioning,
    IndividualDevelopment,
    AttackingBallWork,
    DefensiveBallWork,
    PossessionBallWork,
}

impl DevelopmentSessionId {
    pub fn row(self) -> TestRowId {
        match self {
            DevelopmentSessionId::Conditioning => TestRowId::Conditioning,
            DevelopmentSessionId::HeavyConditioning => TestRowId::HeavyConditioning,
            DevelopmentSessionId::IndividualDevelopment => TestRowId::IndividualDevelopment,
            DevelopmentSessionId::AttackingBallWork => TestRowId::AttackingBallWork,
            DevelopmentSessionId::DefensiveBallWork => TestRowId::DefensiveBallWork,
            DevelopmentSessionId::PossessionBallWork => TestRowId::PossessionBallWork,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            DevelopmentSessionId::Conditioning => "conditioning",
            DevelopmentSessionId::HeavyConditioning => "heavyConditioning",
            DevelopmentSessionId::IndividualDevelopment => "individualDevelopment",
            DevelopmentSessionId::AttackingBallWork => "attackingBallWork",
            DevelopmentSessionId::DefensiveBallWork => "defensiveBallWork",
            DevelopmentSessionId::PossessionBallWork => "possessionBallWork",
        }
    }
}

/// A row of the training test.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TestRowId {
    NoTraining,
    Rest,
    Conditioning,
    HeavyConditioning,
    IndividualDevelopment,
    AttackingBallWork,
    DefensiveBallWork,
    PossessionBallWork,
    ConditioningDefensive,
    DefensiveX3,
    ConditioningAttacking,
    AttackingX3,
    LightConditioningConditioningAttackingDefensive,
}

/// The 36 outfield attributes the test tracked, in the source's column order.
pub const TESTED_KEYS: [AttributeKey; 36] = [
    Passing,
    Crossing,
    Marking,
    PenaltyTaking,
    Technique,
    Corners,
    LongThrows,
    Dribbling,
    Tackling,
    FreeKickTaking,
    Finishing,
    FirstTouch,
    Heading,
    LongShots,
    Flair,
    Positioning,
    WorkRate,
    Concentration,
    Decisions,
    Leadership,
    Aggression,
    Vision,
    TeamWork,
    OffTheBall,
    Determination,
    Bravery,
    Anticipation,
    Composure,
    Acceleration,
    JumpingReach,
    Agility,
    Stamina,
    Balance,
    Strength,
    Pace,
    NaturalFitness,
];

#[derive(Debug)]
pub struct TrainingTestRow {
    pub id: TestRowId,
    pub label: &'static str,
    /// CA gained over the season.
    pub ca: f64,
    /// Attribute change over the season (1-20 scale), in [`TESTED_KEYS`] order.
    pub values: [f64; 36],
}

impl TrainingTestRow {
    /// The season's growth per attribute (0 for the goalkeeping attributes, which were not tested).
    pub fn growth(&self) -> &'static AttrMap<f64> {
        &growth_maps()[ROW_ORDER.iter().position(|r| *r == self.id).unwrap_or(0)]
    }
}

const ROW_ORDER: [TestRowId; 13] = [
    TestRowId::NoTraining,
    TestRowId::Rest,
    TestRowId::Conditioning,
    TestRowId::HeavyConditioning,
    TestRowId::IndividualDevelopment,
    TestRowId::AttackingBallWork,
    TestRowId::DefensiveBallWork,
    TestRowId::PossessionBallWork,
    TestRowId::ConditioningDefensive,
    TestRowId::DefensiveX3,
    TestRowId::ConditioningAttacking,
    TestRowId::AttackingX3,
    TestRowId::LightConditioningConditioningAttackingDefensive,
];

pub static TRAINING_TEST: [TrainingTestRow; 13] = [
    TrainingTestRow {
        id: TestRowId::NoTraining,
        label: "No training, no focus",
        ca: 10.7,
        values: [
            -0.52, -0.24, -0.66, 1.16, -0.6, -0.52, 1.38, -0.44, -1.48, -0.64, -0.42, -0.36, -0.38, 2.04, -0.74, -0.74,
            0.82, -0.62, 0.56, 1.54, 0.0, 0.46, 0.54, 0.54, 0.06, 0.14, 0.54, 0.58, 1.54, 1.48, 1.38, 1.78, 1.62, 1.86,
            1.64, 0.58,
        ],
    },
    TrainingTestRow {
        id: TestRowId::Rest,
        label: "Rest",
        ca: 11.3,
        values: [
            -0.6, -0.2, -0.67, 1.17, -0.83, -0.63, 1.03, -0.57, -1.67, -0.77, -0.47, -0.5, -0.67, 1.93, -0.73, -0.67,
            0.57, -0.77, 0.2, 1.43, 0.0, 0.17, 0.63, 0.5, 0.1, -0.1, 0.57, 0.07, 2.67, 1.0, 1.07, 1.1, 1.2, 1.13, 2.7,
            0.2,
        ],
    },
    TrainingTestRow {
        id: TestRowId::Conditioning,
        label: "Conditioning",
        ca: 24.8,
        values: [
            0.47, 0.63, 0.17, 1.17, 0.5, 0.1, 1.63, 0.67, -0.47, 0.17, 0.43, 0.5, 0.3, 1.67, 0.4, 0.03, 1.23, -0.03,
            1.47, 1.17, 0.0, 1.3, 0.53, 1.4, 0.0, 0.23, 1.33, 1.33, 2.67, 1.1, 2.1, 2.07, 2.03, 2.43, 2.7, 1.47,
        ],
    },
    TrainingTestRow {
        id: TestRowId::HeavyConditioning,
        label: "Heavy Conditioning",
        ca: 24.6,
        values: [
            0.33, 0.5, 0.0, 1.3, 0.3, 0.13, 0.9, 0.53, -0.57, 0.03, 0.57, 0.53, 0.4, 1.73, 0.4, 0.03, 0.9, 0.0, 1.43,
            1.53, 0.0, 1.2, 0.53, 1.5, 0.03, 0.1, 1.17, 1.4, 2.77, 1.3, 2.23, 2.0, 1.97, 2.2, 2.77, 1.33,
        ],
    },
    TrainingTestRow {
        id: TestRowId::IndividualDevelopment,
        label: "Individual Development",
        ca: 22.3,
        values: [
            0.53, 0.87, 0.4, 1.4, 0.57, 0.3, 1.4, 0.7, 0.13, 0.4, 0.6, 0.53, 0.4, 1.57, 0.47, 0.47, 0.3, 0.33, 1.6,
            1.4, 0.0, 1.47, 0.4, 1.3, 0.13, 0.17, 1.4, 1.4, 2.77, 0.77, 0.83, 1.13, 0.97, 1.13, 2.67, 0.37,
        ],
    },
    TrainingTestRow {
        id: TestRowId::AttackingBallWork,
        label: "Attacking Ball Work",
        ca: 25.1,
        values: [
            0.87, 1.77, 0.23, 1.2, 0.7, 0.27, 1.63, 0.9, -0.33, 0.27, 1.2, 0.8, 0.63, 1.7, 0.93, 0.2, 0.43, 0.3, 2.33,
            1.4, 0.0, 2.13, 0.87, 2.27, 0.03, -0.03, 2.1, 2.17, 2.7, 0.63, 0.7, 0.9, 1.0, 0.8, 2.63, 0.27,
        ],
    },
    TrainingTestRow {
        id: TestRowId::DefensiveBallWork,
        label: "Defensive Ball Work",
        ca: 24.8,
        values: [
            0.8, 0.77, 1.33, 1.1, 0.87, 0.3, 1.5, 0.73, 0.7, 0.27, 0.53, 0.8, 0.6, 1.77, 0.6, 1.1, 0.43, 1.23, 1.73,
            1.57, 0.0, 1.6, 0.53, 1.57, 0.07, 0.03, 1.83, 1.5, 2.63, 1.13, 0.73, 1.03, 1.13, 1.3, 2.67, 0.47,
        ],
    },
    TrainingTestRow {
        id: TestRowId::PossessionBallWork,
        label: "Possession Ball Work",
        ca: 26.7,
        values: [
            1.47, 1.43, 0.3, 1.33, 1.3, 0.23, 1.57, 1.53, -0.17, 0.4, 0.9, 1.5, 1.1, 1.7, 1.13, 0.3, 0.5, 0.23, 2.23,
            1.4, 0.0, 1.9, 0.93, 1.67, 0.0, 0.1, 2.13, 1.63, 2.73, 0.53, 0.8, 1.07, 1.17, 1.27, 2.87, 0.6,
        ],
    },
    TrainingTestRow {
        id: TestRowId::ConditioningDefensive,
        label: "Conditioning + Defensive Ball Work",
        ca: 30.2,
        values: [
            0.75, 0.85, 1.05, 1.35, 0.7, 0.35, 1.55, 0.9, 0.55, 0.3, 0.75, 1.05, 0.6, 1.8, 0.8, 0.9, 1.1, 1.0, 2.5,
            1.5, 0.0, 1.8, 0.9, 1.65, 0.0, 0.2, 2.45, 1.9, 2.45, 1.15, 2.2, 2.15, 2.05, 2.1, 2.8, 1.25,
        ],
    },
    TrainingTestRow {
        id: TestRowId::DefensiveX3,
        label: "Defensive Ball Work x3",
        ca: 29.9,
        values: [
            1.3, 1.25, 1.05, 1.4, 1.3, 0.45, 1.25, 1.35, 0.75, 0.4, 0.85, 1.0, 1.25, 1.5, 1.05, 1.2, 0.55, 1.1, 2.4,
            1.5, 0.0, 2.15, 0.95, 1.9, 0.05, 0.15, 2.1, 1.85, 2.5, 1.25, 1.35, 1.55, 1.9, 1.6, 2.45, 0.6,
        ],
    },
    TrainingTestRow {
        id: TestRowId::ConditioningAttacking,
        label: "Conditioning + Attacking Ball Work",
        ca: 31.1,
        values: [
            1.15, 1.9, 0.5, 1.0, 0.85, 0.35, 1.35, 1.1, 0.15, 0.5, 1.2, 1.0, 0.6, 1.65, 1.2, 0.6, 1.1, 0.35, 2.3, 1.45,
            0.0, 2.15, 0.9, 1.85, 0.1, 0.15, 2.1, 2.1, 2.9, 1.3, 2.05, 2.15, 2.05, 2.25, 3.05, 1.25,
        ],
    },
    TrainingTestRow {
        id: TestRowId::AttackingX3,
        label: "Attacking Ball Work x3",
        ca: 32.0,
        values: [
            1.35, 2.1, 0.75, 1.4, 1.05, 0.35, 1.6, 1.35, 0.4, 0.4, 1.75, 1.05, 1.05, 1.45, 1.2, 0.85, 0.8, 0.75, 2.6,
            1.4, 0.0, 2.65, 1.05, 2.4, 0.0, 0.0, 2.85, 2.0, 2.65, 1.1, 1.5, 1.8, 1.8, 1.8, 2.9, 0.7,
        ],
    },
    TrainingTestRow {
        id: TestRowId::LightConditioningConditioningAttackingDefensive,
        label: "Light Conditioning + Conditioning + Attacking Ball Work + Defensive Ball Work",
        ca: 33.2,
        values: [
            0.95, 1.75, 1.05, 1.45, 1.35, 0.4, 1.4, 1.3, 0.25, 0.5, 1.35, 1.5, 0.8, 1.7, 1.15, 0.95, 1.15, 1.05, 2.45,
            1.45, 0.0, 2.2, 1.0, 2.15, 0.0, -0.15, 2.75, 2.25, 2.75, 1.4, 2.2, 1.85, 1.8, 2.3, 2.85, 1.15,
        ],
    },
];

fn growth_maps() -> &'static [AttrMap<f64>; 13] {
    static MAPS: OnceLock<[AttrMap<f64>; 13]> = OnceLock::new();
    MAPS.get_or_init(|| {
        std::array::from_fn(|i| {
            let mut m = AttrMap::<f64>::default();
            for (k, v) in TESTED_KEYS.iter().zip(TRAINING_TEST[i].values) {
                m[*k] = v;
            }
            m
        })
    })
}

/// The test row by id.
pub fn training_test(id: TestRowId) -> &'static TrainingTestRow {
    &TRAINING_TEST[ROW_ORDER.iter().position(|r| *r == id).unwrap_or(0)]
}

/// The six sessions that grow attributes. Every other session tested grew CA no more than resting.
pub const DEVELOPMENT_SESSIONS: [DevelopmentSessionId; 6] = [
    DevelopmentSessionId::PossessionBallWork,
    DevelopmentSessionId::AttackingBallWork,
    DevelopmentSessionId::DefensiveBallWork,
    DevelopmentSessionId::Conditioning,
    DevelopmentSessionId::HeavyConditioning,
    DevelopmentSessionId::IndividualDevelopment,
];

/// Which training emphasis a position group gets in the growth model (and which OOP training role is advised).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GrowthProfileId {
    Defensive,
    Balanced,
    Attacking,
}

/// `GROUP_PROFILE`; None for GK.
pub fn group_profile(g: PositionGroup) -> Option<GrowthProfileId> {
    use PositionGroup::*;
    Some(match g {
        GK => return None,
        CB | FB | WB | DM => GrowthProfileId::Defensive,
        CM => GrowthProfileId::Balanced,
        WM | AMW | AMC | ST => GrowthProfileId::Attacking,
    })
}

fn profile_rows(id: GrowthProfileId) -> &'static [TestRowId] {
    match id {
        GrowthProfileId::Defensive => &[TestRowId::ConditioningDefensive, TestRowId::DefensiveX3],
        GrowthProfileId::Balanced => &[TestRowId::LightConditioningConditioningAttackingDefensive],
        GrowthProfileId::Attacking => &[TestRowId::ConditioningAttacking, TestRowId::AttackingX3],
    }
}

/// Mean season growth of the schedules that represent each profile.
pub fn profile_growth(id: GrowthProfileId) -> &'static AttrMap<f64> {
    static CACHE: OnceLock<[AttrMap<f64>; 3]> = OnceLock::new();
    let all = CACHE.get_or_init(|| {
        [GrowthProfileId::Defensive, GrowthProfileId::Balanced, GrowthProfileId::Attacking].map(|id| {
            let rows: Vec<&AttrMap<f64>> = profile_rows(id).iter().map(|r| training_test(*r).growth()).collect();
            let mut out = AttrMap::<f64>::default();
            for k in TESTED_KEYS {
                out[k] = rows.iter().fold(0.0, |a, g| a + g[k]) / rows.len() as f64;
            }
            out
        })
    });
    &all[id as usize]
}

/// Attributes the GK coach trains (FM27 Set Coach Assignments hover, fm-scoring `weights/fm27_staff.md`).
pub const GK_COACH_KEYS: [AttributeKey; 18] = [
    AerialReach,
    Anticipation,
    CommandOfArea,
    Communication,
    Composure,
    Concentration,
    Decisions,
    FirstTouch,
    Handling,
    Kicking,
    OneOnOnes,
    Passing,
    Positioning,
    Reflexes,
    RushingOutTendency,
    Technique,
    Throwing,
    Vision,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CoachingGroupId {
    Fitness,
    PossessionTechnical,
    PossessionTactical,
    AttackingTactical,
    DefendingTactical,
    AttackingTechnical,
    DefendingTechnical,
    SetPieces,
    Goalkeeping,
}

#[derive(Debug, PartialEq)]
pub struct CoachingGroup {
    pub id: CoachingGroupId,
    pub label: &'static str,
    /// Coach attributes that decide how well this group is coached.
    pub coach_attributes: &'static str,
    pub keys: &'static [AttributeKey],
}

/// FM27 coaching groups and the player attributes each trains (fm-scoring `weights/fm27_staff.md`).
pub static COACHING_GROUPS: [CoachingGroup; 9] = [
    CoachingGroup {
        id: CoachingGroupId::Fitness,
        label: "Fitness",
        coach_attributes: "Fitness",
        keys: &[Acceleration, Agility, Balance, JumpingReach, NaturalFitness, Pace, Stamina, Strength, WorkRate],
    },
    CoachingGroup {
        id: CoachingGroupId::PossessionTechnical,
        label: "Possession technical",
        coach_attributes: "Possession and Technical",
        keys: &[Dribbling, FirstTouch, Heading, Passing, Technique],
    },
    CoachingGroup {
        id: CoachingGroupId::PossessionTactical,
        label: "Possession tactical",
        coach_attributes: "Possession and Tactical",
        keys: &[Anticipation, Decisions, TeamWork, Vision],
    },
    CoachingGroup {
        id: CoachingGroupId::AttackingTactical,
        label: "Attacking tactical",
        coach_attributes: "Attacking and Tactical",
        keys: &[Composure, Flair, OffTheBall],
    },
    CoachingGroup {
        id: CoachingGroupId::DefendingTactical,
        label: "Defending tactical",
        coach_attributes: "Defending and Tactical",
        keys: &[Aggression, Concentration, Positioning],
    },
    CoachingGroup {
        id: CoachingGroupId::AttackingTechnical,
        label: "Attacking technical",
        coach_attributes: "Attacking and Technical",
        keys: &[Crossing, Finishing, LongShots],
    },
    CoachingGroup {
        id: CoachingGroupId::DefendingTechnical,
        label: "Defending technical",
        coach_attributes: "Defending and Technical",
        keys: &[Marking, Tackling],
    },
    CoachingGroup {
        id: CoachingGroupId::SetPieces,
        label: "Set pieces",
        coach_attributes: "Set Pieces",
        keys: &[Corners, FreeKickTaking, LongThrows, PenaltyTaking],
    },
    CoachingGroup {
        id: CoachingGroupId::Goalkeeping,
        label: "Goalkeeping",
        coach_attributes: "Goalkeeping",
        keys: &GK_COACH_KEYS,
    },
];

pub fn coaching_group(id: CoachingGroupId) -> &'static CoachingGroup {
    &COACHING_GROUPS[id as usize]
}

/// Age past which attributes grow little. Goalkeepers develop about three years longer (fm-scoring training notes).
pub fn development_end_age(is_goalkeeper: bool) -> u16 {
    if is_goalkeeper { 27 } else { 24 }
}
