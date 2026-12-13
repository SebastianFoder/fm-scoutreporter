//! Settings every screen shares, without a UI framework (ports of the providers in
//! components/WeightConfig.tsx, HighlightedAttributesConfig.tsx and AttributeColorConfig.tsx):
//! weight profiles (`weightProfiles`), highlighted attribute columns (`highlightProfiles`) and
//! attribute colour bands (`attributeColorProfiles`). Loading migrates and cleans up what the web
//! app stored, and the types serialise to the same JSON, so the website (localStorage) and the
//! desktop app (ui-state.json) share the shapes.

use crate::fm27::benchmarks::{FM27_ROLES, fm27_benchmark_profiles};
use crate::fm27::profile_migration::{StoredWeightConfig, WEIGHT_SEED_VERSION, migrate_weight_config};
use crate::scoring::{CompiledWeights, LEGACY_EMPHASIS};
use crate::weights::BuiltIn;
use crate::{AttributeKey, AttributeWeights, WeightEmphasis, WeightProfile};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Storage keys, as the web app wrote them (localStorage) and the desktop app keeps them.
pub mod keys {
    pub const WEIGHT_PROFILES: &str = "weightProfiles";
    pub const HIGHLIGHT_PROFILES: &str = "highlightProfiles";
    pub const ATTRIBUTE_COLOR_PROFILES: &str = "attributeColorProfiles";
}
// ---------------------------------------------------------------------------------------------
// Weight profiles ("weightProfiles")

/// Upper bound of a weight.
pub const WEIGHT_MAX: f64 = 20.0;
/// The built-in "Default" profile (no weights).
pub const DEFAULT_PROFILE_ID: &str = "default";
const DEFAULT_PROFILE_NAME: &str = "Default";
/// Selected on a first visit: the attacking midfielder / winger benchmark.
const FIRST_RUN_ACTIVE_ID: &str = "fm27-10";

pub fn default_weight_profile() -> WeightProfile {
    WeightProfile {
        id: DEFAULT_PROFILE_ID.into(),
        name: DEFAULT_PROFILE_NAME.into(),
        emphasis: Some(WeightEmphasis::Linear),
        ..Default::default()
    }
}

/// A weight rounded and clamped to 0..=20 (`clampWeight`).
pub fn clamp_weight(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    value.round().clamp(0.0, WEIGHT_MAX)
}

/// Every attribute's weight present and clamped, and an emphasis (`withNormalizedWeights`).
pub fn normalize_weight_profile(mut profile: WeightProfile) -> WeightProfile {
    let mut weights = AttributeWeights::new();
    for &k in AttributeKey::ALL.iter() {
        weights.set(k, clamp_weight(profile.weights.get(k).unwrap_or(0.0)));
    }
    profile.weights = weights;
    if profile.emphasis.is_none() {
        profile.emphasis = Some(if profile.built_in.is_some() { WeightEmphasis::Linear } else { LEGACY_EMPHASIS });
    }
    profile
}

/// The config of a first visit: Default plus the FM27 benchmarks, the attacking midfielder selected.
pub fn initial_weight_config() -> StoredWeightConfig {
    let profiles = std::iter::once(default_weight_profile())
        .chain(fm27_benchmark_profiles())
        .map(normalize_weight_profile)
        .collect();
    StoredWeightConfig { active_id: FIRST_RUN_ACTIVE_ID.into(), profiles, seeded: Some(WEIGHT_SEED_VERSION) }
}

/// Make a stored profile readable as a `WeightProfile` the way the React app read it leniently:
/// non-numeric weights count as 0, an emphasis other than 1 or 2 is dropped (normalising picks one).
fn sanitize_profile(value: &mut Value) {
    let Some(obj) = value.as_object_mut() else { return };
    for key in ["id", "name"] {
        if !obj.get(key).is_some_and(Value::is_string) {
            obj.insert(key.into(), Value::String(String::new()));
        }
    }
    if !obj.get("description").is_none_or(Value::is_string) {
        obj.remove("description");
    }
    if !matches!(obj.get("emphasis").and_then(Value::as_f64), Some(e) if e == 1.0 || e == 2.0) {
        obj.remove("emphasis");
    }
    if obj.get("builtIn").and_then(Value::as_str) != Some("fm27") {
        obj.remove("builtIn");
    }
    let weights = match obj.remove("weights") {
        Some(Value::Object(map)) => {
            map.into_iter().map(|(k, v)| (k, if v.is_number() { v } else { Value::from(0) })).collect::<Map<_, _>>()
        }
        _ => Map::new(),
    };
    obj.insert("weights".into(), Value::Object(weights));
}

/// The stored weight config as the React app loaded it: migrated to the current benchmarks and
/// normalised; the first-visit config when there is none or it does not parse.
pub fn load_weight_config(raw: Option<&str>) -> StoredWeightConfig {
    let Some(mut value) = raw.and_then(|r| serde_json::from_str::<Value>(r).ok()) else { return initial_weight_config() };
    let Some(obj) = value.as_object_mut() else { return initial_weight_config() };
    let Some(Value::Array(profiles)) = obj.get_mut("profiles") else { return initial_weight_config() };
    if profiles.is_empty() {
        return initial_weight_config();
    }
    profiles.iter_mut().for_each(sanitize_profile);
    let Ok(profiles) = serde_json::from_value::<Vec<WeightProfile>>(Value::Array(std::mem::take(profiles))) else {
        return initial_weight_config();
    };
    let active_id = obj.get("activeId").and_then(Value::as_str).unwrap_or(DEFAULT_PROFILE_ID).to_string();
    let seeded = obj.get("seeded").and_then(Value::as_u64).map(|s| s as u32);
    let migrated = migrate_weight_config(StoredWeightConfig {
        active_id,
        profiles: profiles.into_iter().map(normalize_weight_profile).collect(),
        seeded,
    });
    StoredWeightConfig { profiles: migrated.profiles.into_iter().map(normalize_weight_profile).collect(), ..migrated }
}

/// The selected weight profile and the emphasis it scores with.
#[derive(Clone, Debug, PartialEq)]
pub struct ActiveWeights {
    pub profile: WeightProfile,
    pub emphasis: WeightEmphasis,
}

impl ActiveWeights {
    pub fn of(config: &StoredWeightConfig) -> ActiveWeights {
        let profile = config
            .profiles
            .iter()
            .find(|p| p.id == config.active_id)
            .or_else(|| config.profiles.first())
            .cloned()
            .unwrap_or_else(|| normalize_weight_profile(default_weight_profile()));
        let emphasis = profile.emphasis.unwrap_or(LEGACY_EMPHASIS);
        ActiveWeights { profile, emphasis }
    }

    pub fn weights(&self) -> &AttributeWeights {
        &self.profile.weights
    }

    /// The weights prepared for scoring many players.
    pub fn compiled(&self) -> CompiledWeights {
        CompiledWeights::new(&self.profile.weights, self.emphasis)
    }

    /// A profile with no weights scores everyone 0.
    pub fn has_weights(&self) -> bool {
        self.profile.weights.iter().any(|(_, w)| w > 0.0)
    }
}

/// A weight profile's name for display (`useProfileName`): the FM27 built-ins in the current
/// language ("FM27 · Défenseur central"), any name the user typed as typed. `role_name` looks up
/// `fm.fm27Roles.<id>` in the current language (None when the catalog lacks it).
pub fn profile_name(profile: &WeightProfile, role_name: impl Fn(&str) -> Option<String>) -> String {
    let default_name = FM27_ROLES.iter().find(|r| r.profile_id == profile.id).map(|r| r.name);
    if profile.built_in == Some(BuiltIn::Fm27) && default_name == Some(profile.name.as_str())
        && let Some(role) = role_name(&profile.id)
    {
        format!("FM27 · {role}")
    } else {
        profile.name.clone()
    }
}

// ---------------------------------------------------------------------------------------------
// Highlighted attributes ("highlightProfiles")

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HighlightProfile {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// Attribute keys (camelCase), in the order they were picked.
    #[serde(default)]
    pub highlighted: Vec<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HighlightConfig {
    #[serde(rename = "activeId", default)]
    pub active_id: String,
    #[serde(default)]
    pub profiles: Vec<HighlightProfile>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl HighlightConfig {
    pub fn initial() -> Self {
        let profile = HighlightProfile {
            id: DEFAULT_PROFILE_ID.into(),
            name: DEFAULT_PROFILE_NAME.into(),
            highlighted: ["finishing", "offTheBall", "pace"].map(String::from).to_vec(),
            extra: Map::new(),
        };
        HighlightConfig { active_id: DEFAULT_PROFILE_ID.into(), profiles: vec![profile], extra: Map::new() }
    }

    pub fn load(raw: Option<&str>) -> Self {
        raw.and_then(|r| serde_json::from_str::<HighlightConfig>(r).ok())
            .filter(|c| !c.profiles.is_empty())
            .unwrap_or_else(Self::initial)
    }

    /// Index of the active profile (the first when the id is unknown).
    pub fn active_index(&self) -> usize {
        self.profiles.iter().position(|p| p.id == self.active_id).unwrap_or(0)
    }

    /// The active profile's columns (keys this version does not know are left out).
    pub fn highlighted(&self) -> Vec<AttributeKey> {
        self.profiles
            .get(self.active_index())
            .map(|p| p.highlighted.iter().filter_map(|k| AttributeKey::parse(k)).collect())
            .unwrap_or_default()
    }
}

// ---------------------------------------------------------------------------------------------
// Attribute colours ("attributeColorProfiles")

/// The colour band of an attribute value (the `.attr[data-band]` styles).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttributeBand {
    Excellent,
    Good,
    Average,
    Low,
}

impl AttributeBand {
    pub const fn as_str(self) -> &'static str {
        match self {
            AttributeBand::Excellent => "excellent",
            AttributeBand::Good => "good",
            AttributeBand::Average => "average",
            AttributeBand::Low => "low",
        }
    }
}

/// Lowest value of each band.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Thresholds {
    #[serde(serialize_with = "ser_js_number")]
    pub excellent: f64,
    #[serde(serialize_with = "ser_js_number")]
    pub good: f64,
    #[serde(serialize_with = "ser_js_number")]
    pub average: f64,
}

impl Default for Thresholds {
    fn default() -> Self {
        Thresholds { excellent: 16.0, good: 11.0, average: 6.0 }
    }
}

/// Writes whole numbers without a fraction, like JSON.stringify.
fn ser_js_number<S: serde::Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
    if v.fract() == 0.0 && v.abs() < 9.0e15 { s.serialize_i64(*v as i64) } else { s.serialize_f64(*v) }
}

/// `getBandForValue`.
pub fn band_for_value(value: f64, t: &Thresholds) -> AttributeBand {
    if value >= t.excellent {
        AttributeBand::Excellent
    } else if value >= t.good {
        AttributeBand::Good
    } else if value >= t.average {
        AttributeBand::Average
    } else {
        AttributeBand::Low
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColourProfile {
    pub id: String,
    pub name: String,
    pub thresholds: Thresholds,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColourConfig {
    #[serde(rename = "activeId")]
    pub active_id: String,
    pub profiles: Vec<ColourProfile>,
}

impl ColourConfig {
    pub fn initial() -> Self {
        ColourConfig {
            active_id: DEFAULT_PROFILE_ID.into(),
            profiles: vec![ColourProfile {
                id: DEFAULT_PROFILE_ID.into(),
                name: DEFAULT_PROFILE_NAME.into(),
                thresholds: Thresholds::default(),
            }],
        }
    }

    /// The stored config, each profile cleaned up as `migrateStoredConfig` did.
    pub fn load(raw: Option<&str>) -> Self {
        let Some(value) = raw.and_then(|r| serde_json::from_str::<Value>(r).ok()) else { return Self::initial() };
        let Some(list) = value.get("profiles").and_then(Value::as_array).filter(|l| !l.is_empty()) else {
            return Self::initial();
        };
        let defaults = Thresholds::default();
        let clamp = |v: Option<&Value>, fallback: f64| {
            let n = match v {
                Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
                Some(Value::String(s)) => s.trim().parse::<f64>().unwrap_or(if s.trim().is_empty() { 0.0 } else { f64::NAN }),
                Some(Value::Bool(b)) => f64::from(u8::from(*b)),
                Some(Value::Null) => 0.0,
                _ => f64::NAN,
            };
            if n.is_finite() { n.round().clamp(0.0, 20.0) } else { fallback }
        };
        let profiles: Vec<ColourProfile> = list
            .iter()
            .filter_map(|p| {
                let id = p.get("id")?.as_str()?.to_string();
                let t = p.get("thresholds");
                Some(ColourProfile {
                    id,
                    name: p.get("name").and_then(Value::as_str).unwrap_or("Profile").to_string(),
                    thresholds: Thresholds {
                        excellent: clamp(t.and_then(|t| t.get("excellent")), defaults.excellent),
                        good: clamp(t.and_then(|t| t.get("good")), defaults.good),
                        average: clamp(t.and_then(|t| t.get("average")), defaults.average),
                    },
                })
            })
            .collect();
        if profiles.is_empty() {
            return Self::initial();
        }
        let active_id = value
            .get("activeId")
            .and_then(Value::as_str)
            .filter(|id| profiles.iter().any(|p| p.id == *id))
            .map(str::to_string)
            .unwrap_or_else(|| profiles[0].id.clone());
        ColourConfig { active_id, profiles }
    }

    pub fn active_index(&self) -> usize {
        self.profiles.iter().position(|p| p.id == self.active_id).unwrap_or(0)
    }

    pub fn thresholds(&self) -> Thresholds {
        self.profiles.get(self.active_index()).map(|p| p.thresholds).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_visit_weights() {
        let c = load_weight_config(None);
        assert_eq!(c.active_id, "fm27-10");
        assert_eq!(c.profiles[0].id, "default");
        assert_eq!(c.profiles.len(), 7);
        assert!(c.profiles.iter().all(|p| p.weights.len() == AttributeKey::ALL.len()));
        assert_eq!(c.seeded, Some(WEIGHT_SEED_VERSION));
        assert_eq!(ActiveWeights::of(&c).emphasis, WeightEmphasis::Linear);
    }

    #[test]
    fn loads_old_and_odd_weight_configs() {
        // A custom profile saved before emphasis existed keeps squared weighting; odd values are cleaned up.
        let raw = r#"{"activeId":"p1","profiles":[{"id":"p1","name":"Mine","weights":{"pace":25,"acceleration":"x","nope":3}}]}"#;
        let c = load_weight_config(Some(raw));
        assert_eq!(c.active_id, "p1");
        let p = &c.profiles[0];
        assert_eq!(p.weights.get(AttributeKey::Pace), Some(20.0));
        assert_eq!(p.weights.get(AttributeKey::Acceleration), Some(0.0));
        assert_eq!(p.emphasis, Some(WeightEmphasis::Squared));
        // Seeding added the FM27 benchmarks.
        assert!(c.profiles.iter().any(|p| p.id == "fm27-gk"));
        // Already migrated: unchanged, and written back in the same shape.
        let again = load_weight_config(Some(&serde_json::to_string(&c).unwrap()));
        assert_eq!(again, c);
        assert_eq!(load_weight_config(Some("{\"profiles\":[]}")), initial_weight_config());
        assert_eq!(load_weight_config(Some("nope")), initial_weight_config());
    }

    #[test]
    fn highlight_and_colour_configs() {
        let h = HighlightConfig::load(None);
        assert_eq!(h.highlighted(), vec![AttributeKey::Finishing, AttributeKey::OffTheBall, AttributeKey::Pace]);
        let raw = r#"{"activeId":"b","profiles":[{"id":"a","name":"A","highlighted":[]},{"id":"b","name":"B","highlighted":["pace","bogus"]}]}"#;
        let h = HighlightConfig::load(Some(raw));
        assert_eq!(h.highlighted(), vec![AttributeKey::Pace]);
        assert_eq!(serde_json::to_string(&h).unwrap(), raw);

        let c = ColourConfig::load(Some(r#"{"activeId":"x","profiles":[{"id":"a","thresholds":{"excellent":"18","good":40}},{"name":"no id"}]}"#));
        assert_eq!(c.active_id, "a");
        assert_eq!(c.profiles.len(), 1);
        assert_eq!(c.profiles[0].name, "Profile");
        assert_eq!(c.thresholds(), Thresholds { excellent: 18.0, good: 20.0, average: 6.0 });
        assert_eq!(
            serde_json::to_string(&ColourConfig::initial()).unwrap(),
            r#"{"activeId":"default","profiles":[{"id":"default","name":"Default","thresholds":{"excellent":16,"good":11,"average":6}}]}"#
        );
        let t = Thresholds::default();
        assert_eq!(band_for_value(16.0, &t), AttributeBand::Excellent);
        assert_eq!(band_for_value(10.0, &t), AttributeBand::Average);
        assert_eq!(band_for_value(5.0, &t), AttributeBand::Low);
    }

    #[test]
    fn profile_names() {
        let c = load_weight_config(None);
        let builtin = c.profiles.iter().find(|p| p.id == "fm27-10").unwrap();
        assert_eq!(profile_name(builtin, |_| Some("Ailier".into())), "FM27 · Ailier");
        assert_eq!(profile_name(builtin, |_| None), builtin.name);
        assert_eq!(profile_name(&c.profiles[0], |_| Some("x".into())), "Default");
    }
}
