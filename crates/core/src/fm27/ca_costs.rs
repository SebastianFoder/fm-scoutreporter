//! FM27 CA cost of one attribute point, per position group (port of fm27/ca-costs.ts).
//! Source: jamiebolden/fm-scoring `docs/ca_costs_fm27.csv`. Attributes not listed cost ~0 CA for that
//! position.

use crate::attributes::AttributeKey;
use crate::attributes::AttributeKey::*;
use serde::{Deserialize, Serialize};

/// Position groups with their own CA cost table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PositionGroup {
    GK,
    CB,
    FB,
    WB,
    DM,
    CM,
    WM,
    AMW,
    AMC,
    ST,
}

impl PositionGroup {
    pub const ALL: [PositionGroup; 10] = [
        PositionGroup::GK,
        PositionGroup::CB,
        PositionGroup::FB,
        PositionGroup::WB,
        PositionGroup::DM,
        PositionGroup::CM,
        PositionGroup::WM,
        PositionGroup::AMW,
        PositionGroup::AMC,
        PositionGroup::ST,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            PositionGroup::GK => "GK",
            PositionGroup::CB => "CB",
            PositionGroup::FB => "FB",
            PositionGroup::WB => "WB",
            PositionGroup::DM => "DM",
            PositionGroup::CM => "CM",
            PositionGroup::WM => "WM",
            PositionGroup::AMW => "AMW",
            PositionGroup::AMC => "AMC",
            PositionGroup::ST => "ST",
        }
    }

    /// Display label (`POSITION_GROUP_LABELS`): "DL/DR" for FB, and so on.
    pub const fn label(self) -> &'static str {
        match self {
            PositionGroup::GK => "GK",
            PositionGroup::CB => "CB",
            PositionGroup::FB => "DL/DR",
            PositionGroup::WB => "WBL/WBR",
            PositionGroup::DM => "DM",
            PositionGroup::CM => "CM",
            PositionGroup::WM => "ML/MR",
            PositionGroup::AMW => "AML/AMR",
            PositionGroup::AMC => "AMC",
            PositionGroup::ST => "ST",
        }
    }

    /// The group's CA cost table, in the source's order.
    pub fn ca_costs(self) -> &'static [(AttributeKey, f64)] {
        match self {
            PositionGroup::GK => GK_COSTS,
            PositionGroup::CB => CB_COSTS,
            PositionGroup::FB => FB_COSTS,
            PositionGroup::DM => DM_COSTS,
            PositionGroup::WB => WB_COSTS,
            PositionGroup::CM => CM_COSTS,
            PositionGroup::WM => WM_COSTS,
            PositionGroup::AMC => AMC_COSTS,
            PositionGroup::AMW => AMW_COSTS,
            PositionGroup::ST => ST_COSTS,
        }
    }
}

impl std::fmt::Display for PositionGroup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

const GK_COSTS: &[(AttributeKey, f64)] = &[
    (Decisions, 10.0),
    (Agility, 8.0),
    (Reflexes, 8.0),
    (Handling, 8.0),
    (Concentration, 6.0),
    (Bravery, 6.0),
    (Acceleration, 6.0),
    (CommandOfArea, 6.0),
    (AerialReach, 6.0),
    (Positioning, 5.0),
    (Kicking, 5.0),
    (Communication, 5.0),
    (Strength, 4.0),
    (OneOnOnes, 4.0),
    (Pace, 3.0),
    (Anticipation, 3.0),
    (Throwing, 3.0),
    (Passing, 3.0),
    (Composure, 2.0),
    (Balance, 2.0),
    (Leadership, 2.0),
    (TeamWork, 2.0),
];

const CB_COSTS: &[(AttributeKey, f64)] = &[
    (Decisions, 10.0),
    (Positioning, 8.0),
    (Marking, 8.0),
    (Agility, 6.0),
    (JumpingReach, 6.0),
    (Strength, 6.0),
    (Acceleration, 6.0),
    (Pace, 5.0),
    (Anticipation, 5.0),
    (Tackling, 5.0),
    (Heading, 5.0),
    (Concentration, 4.0),
    (Stamina, 3.0),
    (Composure, 2.0),
    (Bravery, 2.0),
    (Balance, 2.0),
    (Leadership, 2.0),
    (WorkRate, 2.0),
    (FirstTouch, 2.0),
    (Passing, 2.0),
];

const FB_COSTS: &[(AttributeKey, f64)] = &[
    (Acceleration, 7.0),
    (Decisions, 7.0),
    (Agility, 6.0),
    (Stamina, 6.0),
    (Pace, 5.0),
    (Concentration, 4.0),
    (Strength, 4.0),
    (Positioning, 4.0),
    (Tackling, 4.0),
    (FirstTouch, 3.0),
    (Anticipation, 3.0),
    (Marking, 3.0),
    (Composure, 2.0),
    (Bravery, 2.0),
    (Balance, 2.0),
    (JumpingReach, 2.0),
    (WorkRate, 2.0),
    (TeamWork, 2.0),
    (Technique, 2.0),
    (Vision, 2.0),
    (Passing, 2.0),
    (Heading, 2.0),
    (Crossing, 2.0),
];

const DM_COSTS: &[(AttributeKey, f64)] = &[
    (Decisions, 8.0),
    (Tackling, 7.0),
    (Agility, 6.0),
    (Acceleration, 6.0),
    (Strength, 5.0),
    (Positioning, 5.0),
    (Anticipation, 5.0),
    (Pace, 4.0),
    (Stamina, 4.0),
    (WorkRate, 4.0),
    (FirstTouch, 4.0),
    (Vision, 4.0),
    (Passing, 4.0),
    (Concentration, 3.0),
    (Technique, 3.0),
    (Marking, 3.0),
    (LongShots, 3.0),
    (Composure, 2.0),
    (Balance, 2.0),
    (TeamWork, 2.0),
    (Finishing, 2.0),
    (Dribbling, 2.0),
];

const WB_COSTS: &[(AttributeKey, f64)] = &[
    (Acceleration, 8.0),
    (Stamina, 7.0),
    (Pace, 6.0),
    (Agility, 5.0),
    (Decisions, 5.0),
    (Strength, 4.0),
    (Concentration, 3.0),
    (Technique, 3.0),
    (FirstTouch, 3.0),
    (Positioning, 3.0),
    (Anticipation, 3.0),
    (Tackling, 3.0),
    (Passing, 3.0),
    (Crossing, 3.0),
    (Composure, 2.0),
    (Balance, 2.0),
    (WorkRate, 2.0),
    (TeamWork, 2.0),
    (Vision, 2.0),
    (OffTheBall, 2.0),
    (Marking, 2.0),
    (Dribbling, 2.0),
];

const CM_COSTS: &[(AttributeKey, f64)] = &[
    (Decisions, 7.0),
    (Agility, 6.0),
    (Stamina, 6.0),
    (Acceleration, 6.0),
    (FirstTouch, 6.0),
    (Vision, 6.0),
    (Passing, 6.0),
    (Pace, 5.0),
    (Strength, 4.0),
    (Technique, 4.0),
    (Composure, 3.0),
    (WorkRate, 3.0),
    (Positioning, 3.0),
    (Anticipation, 3.0),
    (Tackling, 3.0),
    (OffTheBall, 3.0),
    (Marking, 3.0),
    (LongShots, 3.0),
    (Concentration, 2.0),
    (Balance, 2.0),
    (TeamWork, 2.0),
    (Finishing, 2.0),
    (Dribbling, 2.0),
];

const WM_COSTS: &[(AttributeKey, f64)] = &[
    (Acceleration, 8.0),
    (Agility, 6.0),
    (Pace, 6.0),
    (Stamina, 5.0),
    (Decisions, 5.0),
    (Crossing, 5.0),
    (Technique, 4.0),
    (FirstTouch, 4.0),
    (Composure, 3.0),
    (Strength, 3.0),
    (WorkRate, 3.0),
    (Anticipation, 3.0),
    (Vision, 3.0),
    (Passing, 3.0),
    (Dribbling, 3.0),
    (Concentration, 2.0),
    (Balance, 2.0),
    (TeamWork, 2.0),
    (Tackling, 2.0),
    (OffTheBall, 2.0),
    (LongShots, 2.0),
    (Finishing, 2.0),
];

const AMC_COSTS: &[(AttributeKey, f64)] = &[
    (Acceleration, 9.0),
    (Pace, 7.0),
    (Agility, 6.0),
    (Stamina, 6.0),
    (Decisions, 6.0),
    (Vision, 6.0),
    (Technique, 5.0),
    (FirstTouch, 5.0),
    (Passing, 4.0),
    (Composure, 3.0),
    (Strength, 3.0),
    (WorkRate, 3.0),
    (Anticipation, 3.0),
    (OffTheBall, 3.0),
    (LongShots, 3.0),
    (Finishing, 3.0),
    (Dribbling, 3.0),
    (Concentration, 2.0),
    (Balance, 2.0),
    (TeamWork, 2.0),
    (Positioning, 2.0),
    (Tackling, 2.0),
];

const AMW_COSTS: &[(AttributeKey, f64)] = &[
    (Pace, 10.0),
    (Acceleration, 10.0),
    (Stamina, 7.0),
    (Agility, 6.0),
    (FirstTouch, 5.0),
    (Decisions, 5.0),
    (Dribbling, 5.0),
    (Crossing, 5.0),
    (Technique, 4.0),
    (Composure, 3.0),
    (Strength, 3.0),
    (WorkRate, 3.0),
    (Anticipation, 3.0),
    (Vision, 3.0),
    (Concentration, 2.0),
    (Balance, 2.0),
    (TeamWork, 2.0),
    (Tackling, 2.0),
    (Passing, 2.0),
    (OffTheBall, 2.0),
    (LongShots, 2.0),
    (Finishing, 2.0),
];

const ST_COSTS: &[(AttributeKey, f64)] = &[
    (Acceleration, 10.0),
    (Finishing, 8.0),
    (Pace, 7.0),
    (Composure, 6.0),
    (Agility, 6.0),
    (Stamina, 6.0),
    (Strength, 6.0),
    (FirstTouch, 6.0),
    (OffTheBall, 6.0),
    (Heading, 6.0),
    (JumpingReach, 5.0),
    (Decisions, 5.0),
    (Anticipation, 5.0),
    (Dribbling, 5.0),
    (Technique, 4.0),
    (Concentration, 2.0),
    (Balance, 2.0),
    (WorkRate, 2.0),
    (Positioning, 2.0),
    (Vision, 2.0),
    (Passing, 2.0),
    (LongShots, 2.0),
    (Crossing, 2.0),
];
