//! A player's FM27 role scores now and at potential (port of fm27/player-scores.ts).

use crate::fm27::benchmarks::{
    Fm27Role, PRIME_BENCHMARK, RoleScore, age_benchmark, fm27_role_scores, is_goalkeeper_position,
};
use crate::player::Player;
use serde::Serialize;

/// One role's score now and (with CA/PA) at projected full potential.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct RoleLine {
    pub role: Fm27Role,
    pub name: &'static str,
    pub current: f64,
    pub potential: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fm27PlayerScores {
    roles: [RoleLine; 5],
    len: u8,
    pub best: RoleScore,
    /// Best role score / age benchmark.
    pub vs_age: f64,
    pub best_potential: Option<RoleScore>,
    /// Best potential role score / the prime (24+) benchmark.
    pub potential_vs_prime: Option<f64>,
}

impl Fm27PlayerScores {
    /// Every role that fits the player (five outfield roles, or GK).
    pub fn roles(&self) -> &[RoleLine] {
        &self.roles[..self.len as usize]
    }
}

/// Score a player on every FM27 benchmark role that fits them, now and at projected full potential.
pub fn fm27_player_scores(p: &Player) -> Fm27PlayerScores {
    let gk = is_goalkeeper_position(&p.raw.position);
    let attrs = &p.raw.attrs;
    let current = fm27_role_scores(|k| attrs[k] as f64, gk);
    let potential = p.potential.as_ref().map(|proj| {
        let pa = &proj.attributes;
        fm27_role_scores(|k| pa[k] as f64, gk)
    });
    let best = current.best();
    let best_potential = potential.as_ref().map(|s| s.best());

    let empty = RoleLine { role: Fm27Role::GK, name: "", current: 0.0, potential: None };
    let mut roles = [empty; 5];
    for (i, c) in current.iter().enumerate() {
        roles[i] = RoleLine {
            role: c.role,
            name: c.name,
            current: c.score,
            potential: potential.as_ref().map(|p| p[i].score),
        };
    }
    Fm27PlayerScores {
        roles,
        len: current.len() as u8,
        best,
        vs_age: best.score / age_benchmark(p.raw.age as f64),
        best_potential,
        potential_vs_prime: best_potential.map(|b| b.score / PRIME_BENCHMARK),
    }
}
