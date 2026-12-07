//! The settings every screen shares, kept parsed (port of the providers in WeightConfig.tsx,
//! HighlightedAttributesConfig.tsx and AttributeColorConfig.tsx): weight profiles (with the FM27
//! built-ins), the highlighted attribute columns and the attribute colour bands. Loaded once from
//! the web app's keys in `ctx.store` with core's loaders, written back on every change.
//!
//! Read them through `Ctx` (any screen):
//! - `ctx.weight_profiles()`: every profile, in the user's order;
//! - `ctx.active_weights()`: the selected profile and its emphasis (`.compiled()` for many players);
//! - `ctx.profile_name(&profile)`: its name in the language ("FM27 · Centre-back" translated);
//! - `ctx.highlighted()`: the attribute columns; `ctx.thresholds()`: the colour bands.
//!
//! `ctx.prefs.weights_rev` (and `highlights_rev`, `colours_rev`) change with every edit, so a
//! screen that caches scores can tell when to score again.

use scoutreporter_core::AttributeKey;
use scoutreporter_core::fm27::profile_migration::StoredWeightConfig;
use scoutreporter_core::settings::{ActiveWeights, ColourConfig, HighlightConfig, Thresholds, load_weight_config};

use crate::store::{LocalStore, keys};

#[derive(Clone, Debug)]
pub struct Prefs {
    pub weights: StoredWeightConfig,
    pub active: ActiveWeights,
    pub highlights: HighlightConfig,
    pub highlighted: Vec<AttributeKey>,
    pub colours: ColourConfig,
    pub thresholds: Thresholds,
    pub weights_rev: u64,
    pub highlights_rev: u64,
    pub colours_rev: u64,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs::load(&LocalStore::in_memory())
    }
}

impl Prefs {
    /// From the stored keys (the first-visit defaults for missing ones). Nothing is written here:
    /// the Electron settings import (Phase 4) fills only keys that are not set yet.
    pub fn load(store: &LocalStore) -> Prefs {
        let weights = load_weight_config(store.get(keys::WEIGHT_PROFILES));
        let highlights = HighlightConfig::load(store.get(keys::HIGHLIGHT_PROFILES));
        let colours = ColourConfig::load(store.get(keys::ATTRIBUTE_COLOR_PROFILES));
        Prefs {
            active: ActiveWeights::of(&weights),
            highlighted: highlights.highlighted(),
            thresholds: colours.thresholds(),
            weights,
            highlights,
            colours,
            weights_rev: 0,
            highlights_rev: 0,
            colours_rev: 0,
        }
    }

    /// Replace the weight profiles and save them.
    pub fn set_weights(&mut self, config: StoredWeightConfig, store: &mut LocalStore) {
        store.set_json(keys::WEIGHT_PROFILES, &config);
        self.active = ActiveWeights::of(&config);
        self.weights = config;
        self.weights_rev += 1;
    }

    pub fn set_highlights(&mut self, config: HighlightConfig, store: &mut LocalStore) {
        store.set_json(keys::HIGHLIGHT_PROFILES, &config);
        self.highlighted = config.highlighted();
        self.highlights = config;
        self.highlights_rev += 1;
    }

    pub fn set_colours(&mut self, config: ColourConfig, store: &mut LocalStore) {
        store.set_json(keys::ATTRIBUTE_COLOR_PROFILES, &config);
        self.thresholds = config.thresholds();
        self.colours = config;
        self.colours_rev += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_defaults_and_saves_changes_under_the_web_keys() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = LocalStore::open(dir.path());
        let mut p = Prefs::load(&store);
        assert_eq!(p.active.profile.id, "fm27-10");
        assert_eq!(p.highlighted, vec![AttributeKey::Finishing, AttributeKey::OffTheBall, AttributeKey::Pace]);
        assert!(store.is_empty(), "loading writes nothing");

        let mut w = p.weights.clone();
        w.active_id = "fm27-9".into();
        p.set_weights(w, &mut store);
        assert_eq!(p.weights_rev, 1);
        assert_eq!(p.active.profile.id, "fm27-9");
        let again = Prefs::load(&LocalStore::open(dir.path()));
        assert_eq!(again.active.profile.id, "fm27-9");
        assert_eq!(again.weights, p.weights);
    }
}
