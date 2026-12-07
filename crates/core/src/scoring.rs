//! Weight-profile scores (port of scoring.ts).

use crate::attributes::{AttrMap, AttributeKey};
use crate::fm27::benchmarks::weighted_average;
use crate::player::Player;
use crate::weights::{AttributeWeights, WeightEmphasis};

const BASELINE_AVG_ATTRIBUTE: f64 = 13.0;

/// Profiles saved before the emphasis option keep their squared weighting.
pub const LEGACY_EMPHASIS: WeightEmphasis = WeightEmphasis::Squared;

/// A player's value for an attribute (`getPlayerAttributeValue`).
#[inline]
pub fn get_player_attribute_value(p: &Player, key: AttributeKey) -> u8 {
    p.raw.attrs[key]
}

/// Weighted average attribute on FM's 1-20 scale.
pub fn compute_weighted_average(player: &Player, weights: &AttributeWeights, emphasis: WeightEmphasis) -> f64 {
    let attrs = &player.raw.attrs;
    weighted_average(|k| attrs[k] as f64, weights.as_slice(), emphasis.exponent())
}

/// Weighted average for an arbitrary attribute set (e.g. projected potential attributes).
pub fn compute_weighted_average_of(
    attributes: &AttrMap<u8>,
    weights: &AttributeWeights,
    emphasis: WeightEmphasis,
) -> f64 {
    weighted_average(|k| attributes[k] as f64, weights.as_slice(), emphasis.exponent())
}

/// Weighted average scaled so 13 = 100 (e.g. 10 -> 76.9, 16 -> 123.1).
#[inline]
pub fn scale_score(weighted_avg: f64) -> f64 {
    (weighted_avg / BASELINE_AVG_ATTRIBUTE) * 100.0
}

pub fn compute_score(player: &Player, weights: &AttributeWeights, emphasis: WeightEmphasis) -> f64 {
    scale_score(compute_weighted_average(player, weights, emphasis))
}

/// A weight profile prepared for scoring many players: the used weights as (attribute index, weight)
/// with the emphasis applied. Gives exactly the same results as [`compute_weighted_average`].
#[derive(Clone, Debug)]
pub struct CompiledWeights {
    terms: Vec<(u8, f64)>,
    total: f64,
}

impl CompiledWeights {
    pub fn new(weights: &AttributeWeights, emphasis: WeightEmphasis) -> Self {
        let e = emphasis.exponent();
        let mut terms = Vec::with_capacity(weights.len());
        let mut total = 0.0;
        for (k, w) in weights.iter() {
            if w <= 0.0 {
                continue;
            }
            let w_eff = if e == 1 { w } else { w.powi(e) };
            terms.push((k.index() as u8, w_eff));
            total += w_eff;
        }
        CompiledWeights { terms, total }
    }

    /// Weighted average of an attribute array on the 1-20 scale.
    #[inline]
    pub fn average(&self, attrs: &AttrMap<u8>) -> f64 {
        if self.total == 0.0 {
            return 0.0;
        }
        let mut sum = 0.0;
        for &(i, w) in &self.terms {
            sum += attrs.0[i as usize] as f64 * w;
        }
        sum / self.total
    }
}
