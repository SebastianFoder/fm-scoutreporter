//! The FM27 role weights this app used up to v1.23 (port of fm27/fm-scoring-weights.ts):
//! jamiebolden/fm-scoring `weights/fm27.toml`, tuned toward harvestgreen22's FM27 match-engine attribute
//! test (fm-arena thread 20925); the goalkeeper's doubled from the source's 0.5 steps. They are no longer
//! a benchmark. They are kept so saved profiles that still hold them unedited can be moved to the Match
//! Lab weights (see `migrate_weight_config`).

use crate::attributes::AttributeKey::{self, *};

/// (profile id, weights) in the source's order: fm27-cb, fm27-wb6, fm27-10, fm27-9, fm27-gk.
pub const FM_SCORING_FM27_WEIGHTS: [(&str, &[(AttributeKey, f64)]); 5] = [
    (
        "fm27-cb",
        &[
            (Acceleration, 5.0),
            (Anticipation, 3.0),
            (Composure, 2.0),
            (Decisions, 1.0),
            (FirstTouch, 1.0),
            (Heading, 3.0),
            (JumpingReach, 5.0),
            (Pace, 5.0),
            (Passing, 2.0),
            (Positioning, 2.0),
            (Stamina, 1.0),
            (Strength, 3.0),
            (Tackling, 1.0),
            (WorkRate, 1.0),
        ],
    ),
    (
        "fm27-wb6",
        &[
            (Acceleration, 5.0),
            (Anticipation, 3.0),
            (Composure, 1.0),
            (Decisions, 1.0),
            (Dribbling, 3.0),
            (FirstTouch, 1.0),
            (Pace, 5.0),
            (Passing, 2.0),
            (Positioning, 2.0),
            (Stamina, 4.0),
            (Strength, 1.0),
            (Tackling, 1.0),
            (TeamWork, 2.0),
            (WorkRate, 3.0),
        ],
    ),
    (
        "fm27-10",
        &[
            (Acceleration, 5.0),
            (Anticipation, 3.0),
            (Composure, 2.0),
            (Decisions, 1.0),
            (Dribbling, 5.0),
            (Finishing, 1.0),
            (FirstTouch, 1.0),
            (OffTheBall, 2.0),
            (Pace, 5.0),
            (Passing, 2.0),
            (Stamina, 2.0),
            (Strength, 1.0),
            (TeamWork, 1.0),
            (WorkRate, 2.0),
        ],
    ),
    (
        "fm27-9",
        &[
            (Acceleration, 5.0),
            (Anticipation, 3.0),
            (Composure, 2.0),
            (Decisions, 1.0),
            (Dribbling, 3.0),
            (Finishing, 3.0),
            (FirstTouch, 1.0),
            (Heading, 1.0),
            (JumpingReach, 5.0),
            (OffTheBall, 2.0),
            (Pace, 5.0),
            (Stamina, 2.0),
            (Strength, 1.0),
            (TeamWork, 1.0),
            (WorkRate, 2.0),
        ],
    ),
    (
        "fm27-gk",
        &[
            (Acceleration, 6.0),
            (Anticipation, 2.0),
            (AerialReach, 6.0),
            (Agility, 10.0),
            (CommandOfArea, 4.0),
            (Communication, 2.0),
            (Composure, 2.0),
            (Concentration, 2.0),
            (Decisions, 2.0),
            (Handling, 1.0),
            (Kicking, 1.0),
            (OneOnOnes, 2.0),
            (Passing, 2.0),
            (Positioning, 4.0),
            (Reflexes, 10.0),
            (Throwing, 1.0),
        ],
    ),
];

/// The old fm-scoring weights for a profile id, if it was one of them.
pub fn fm_scoring_weights(id: &str) -> Option<&'static [(AttributeKey, f64)]> {
    FM_SCORING_FM27_WEIGHTS.iter().find(|(pid, _)| *pid == id).map(|(_, w)| *w)
}
