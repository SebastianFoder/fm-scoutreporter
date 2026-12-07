//! Saved weight profiles (localStorage `weightProfiles`, also used by the desktop app's window) and their
//! migration to the current benchmarks (port of fm27/profile-migration.ts).
//!
//! `seeded` records which benchmark seeding the config has had:
//! - 1: the five fm-scoring FM27 role profiles were added (v1.x);
//! - 2: the roles moved to the FM Match Lab weights and "WB/6" (`fm27-wb6`) split into `fm27-wb` and `fm27-dm`.

use crate::attributes::AttributeKey;
use crate::fm27::benchmarks::fm27_benchmark_profiles;
use crate::fm27::fm_scoring_weights::fm_scoring_weights;
use crate::weights::{AttributeWeights, WeightProfile};
use serde::{Deserialize, Serialize};

/// The stored config: `{ activeId, profiles, seeded? }`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredWeightConfig {
    pub active_id: String,
    pub profiles: Vec<WeightProfile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seeded: Option<u32>,
}

pub const WEIGHT_SEED_VERSION: u32 = 2;

/// Benchmark profile ids each seed version introduced (deleted ones stay deleted after their seed).
const SEEDED_IDS: [(u32, &[&str]); 2] =
    [(1, &["fm27-cb", "fm27-wb6", "fm27-10", "fm27-9", "fm27-gk"]), (2, &["fm27-wb", "fm27-dm"])];

const OLD_WB6_ID: &str = "fm27-wb6";
const OLD_WB6_NAME: &str = "FM27 · Wing-back / DM (6)";

/// Same weights, treating a missing key as 0 (saved profiles carry every key, the benchmarks only the used ones).
fn same_weights(a: &AttributeWeights, b: &[(AttributeKey, f64)]) -> bool {
    let b_get = |k: AttributeKey| b.iter().find(|(key, _)| *key == k).map(|&(_, v)| v);
    a.iter().all(|(k, v)| v == b_get(k).unwrap_or(0.0)) && b.iter().all(|&(k, v)| a.get(k).unwrap_or(0.0) == v)
}

/// Bring a saved config up to the current benchmarks. Idempotent: a config at WEIGHT_SEED_VERSION is
/// returned as is.
/// - Benchmark profiles the user never edited (weights still exactly fm-scoring's) get the Match Lab
///   weights, name and description; their emphasis stays as the user set it.
/// - Edited ones keep the user's weights. The four roles that still exist keep their id, so "Reset to
///   benchmark" now resets to Match Lab; an edited WB/6 becomes an ordinary custom profile.
/// - An unedited WB/6 is replaced by the new Full-back / Wing-back and Defensive / Central midfielder
///   profiles, at its place in the list; an active WB/6 becomes the Full-back / Wing-back profile.
/// - Benchmark profiles a seed version adds are added once; ones the user deleted later stay deleted.
pub fn migrate_weight_config(config: StoredWeightConfig) -> StoredWeightConfig {
    let seeded = config.seeded.unwrap_or(0);
    if seeded >= WEIGHT_SEED_VERSION {
        return config;
    }

    let benchmarks = fm27_benchmark_profiles();
    let mut active_id = config.active_id;
    let mut wb6_index: Option<usize> = None;
    let mut profiles: Vec<WeightProfile> = Vec::with_capacity(config.profiles.len() + 2);
    for p in config.profiles {
        let old = if seeded < 2 { fm_scoring_weights(&p.id) } else { None };
        let Some(old) = old else {
            profiles.push(p);
            continue;
        };
        let unedited = same_weights(&p.weights, old);
        if p.id == OLD_WB6_ID {
            wb6_index = Some(profiles.len());
            if unedited {
                if active_id == OLD_WB6_ID {
                    active_id = "fm27-wb".into();
                }
            } else {
                let name =
                    if p.name == OLD_WB6_NAME { "Wing-back / DM (6), edited".to_string() } else { p.name.clone() };
                profiles.push(WeightProfile {
                    name,
                    description: Some("Your edit of fm-scoring's former FM27 WB/6 benchmark".into()),
                    built_in: None,
                    ..p
                });
            }
            continue;
        }
        let next = benchmarks.iter().find(|b| b.id == p.id).expect("old fm-scoring ids other than WB/6 still exist");
        if unedited {
            profiles.push(WeightProfile { emphasis: p.emphasis.or(next.emphasis), ..next.clone() });
        } else {
            profiles.push(p);
        }
    }

    let due: Vec<&str> =
        SEEDED_IDS.iter().filter(|(version, _)| seeded < *version).flat_map(|(_, ids)| ids.iter().copied()).collect();
    let added: Vec<WeightProfile> = benchmarks
        .into_iter()
        .filter(|b| due.contains(&b.id.as_str()) && !profiles.iter().any(|p| p.id == b.id))
        .collect();
    // New role profiles take WB/6's place in the list; anything else goes at the end.
    let at = wb6_index.unwrap_or(profiles.len());
    profiles.splice(at..at, added);

    if !profiles.iter().any(|p| p.id == active_id)
        && let Some(first) = profiles.first()
    {
        active_id = first.id.clone();
    }
    StoredWeightConfig { active_id, profiles, seeded: Some(WEIGHT_SEED_VERSION) }
}
