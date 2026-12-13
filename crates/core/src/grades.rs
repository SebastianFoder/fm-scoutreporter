//! Letter grades for a weighted attribute score on FM's 1-20 scale (port of grades.ts): FM27 role
//! scores and weight-profile scores.
//!
//! FM-style A+ to F, plus our own S, S+ and S++ above A+ for the truly elite. Grades step every 0.5 and
//! are anchored on fm-scoring's prime benchmark (13.8, a high-end Championship / low-end Premier League
//! player in their prime), which sits in B-. For reference: on-track 16-year-olds (10.9) are a D,
//! 18-year-olds (12.2) a C-.

use crate::fm27::benchmarks::PRIME_BENCHMARK;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GradeTier {
    S,
    A,
    B,
    C,
    D,
    F,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct GradeStep {
    /// "S++", "A-", "F"...
    pub grade: &'static str,
    pub tier: GradeTier,
    /// Lowest score (1-20 scale) that earns this grade.
    pub min: f64,
}

const fn step(grade: &'static str, tier: GradeTier, min: f64) -> GradeStep {
    GradeStep { grade, tier, min }
}

/// Best grade first.
pub const GRADE_SCALE: [GradeStep; 16] = [
    step("S++", GradeTier::S, 17.5),
    step("S+", GradeTier::S, 17.0),
    step("S", GradeTier::S, 16.5),
    step("A+", GradeTier::A, 16.0),
    step("A", GradeTier::A, 15.5),
    step("A-", GradeTier::A, 15.0),
    step("B+", GradeTier::B, 14.5),
    step("B", GradeTier::B, 14.0),
    step("B-", GradeTier::B, 13.5),
    step("C+", GradeTier::C, 13.0),
    step("C", GradeTier::C, 12.5),
    step("C-", GradeTier::C, 12.0),
    step("D+", GradeTier::D, 11.5),
    step("D", GradeTier::D, 11.0),
    step("D-", GradeTier::D, 10.5),
    step("F", GradeTier::F, f64::NEG_INFINITY),
];

/// Grade for a weighted attribute score on the 1-20 scale.
pub fn grade_for(score: f64) -> &'static GradeStep {
    GRADE_SCALE.iter().find(|g| score >= g.min).unwrap_or(&GRADE_SCALE[GRADE_SCALE.len() - 1])
}

/// The prime benchmark's grade, for copy that explains the scale.
pub fn prime_grade() -> &'static str {
    grade_for(PRIME_BENCHMARK).grade
}
