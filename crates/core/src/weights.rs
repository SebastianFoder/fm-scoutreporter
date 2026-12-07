//! Weight profiles (port of types/weights.ts and weight-profiles.ts).
//!
//! [`AttributeWeights`] keeps its keys in insertion order, like a JavaScript object: scores add the
//! weights up in that order, so the floating-point results match the TypeScript code exactly.

use crate::attributes::AttributeKey;
use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// Weights per attribute (`Partial<Record<AttributeKey, number>>`), in insertion order. Equality
/// ignores the order, like `assert.deepEqual`.
#[derive(Clone, Debug, Default)]
pub struct AttributeWeights(Vec<(AttributeKey, f64)>);

impl AttributeWeights {
    pub fn new() -> Self {
        AttributeWeights(Vec::new())
    }

    pub fn from_pairs(pairs: &[(AttributeKey, f64)]) -> Self {
        let mut w = AttributeWeights(Vec::with_capacity(pairs.len()));
        for &(k, v) in pairs {
            w.set(k, v);
        }
        w
    }

    /// The weight for `k`, None when the key is absent.
    pub fn get(&self, k: AttributeKey) -> Option<f64> {
        self.0.iter().find(|(key, _)| *key == k).map(|&(_, v)| v)
    }

    /// Set a weight; a new key goes last, an existing one keeps its place.
    pub fn set(&mut self, k: AttributeKey, v: f64) {
        match self.0.iter_mut().find(|(key, _)| *key == k) {
            Some(slot) => slot.1 = v,
            None => self.0.push((k, v)),
        }
    }

    pub fn remove(&mut self, k: AttributeKey) {
        self.0.retain(|(key, _)| *key != k);
    }

    /// (key, weight) pairs in insertion order.
    pub fn as_slice(&self) -> &[(AttributeKey, f64)] {
        &self.0
    }

    pub fn iter(&self) -> impl Iterator<Item = (AttributeKey, f64)> + '_ {
        self.0.iter().copied()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl PartialEq for AttributeWeights {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len() && self.0.iter().all(|&(k, v)| other.get(k) == Some(v))
    }
}

impl Serialize for AttributeWeights {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut m = s.serialize_map(Some(self.0.len()))?;
        for (k, v) in &self.0 {
            m.serialize_entry(k.as_str(), &JsNumber(*v))?;
        }
        m.end()
    }
}

/// Serialises whole numbers without a fraction (`3`, not `3.0`), as JSON.stringify does.
pub(crate) struct JsNumber(pub f64);

/// `serialize_with` for an f64 field written like JSON.stringify writes numbers.
pub(crate) fn ser_js_number<S: Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
    JsNumber(*v).serialize(s)
}

impl Serialize for JsNumber {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let v = self.0;
        if v.fract() == 0.0 && v.abs() < 9.0e15 {
            s.serialize_i64(v as i64)
        } else if v.is_finite() {
            s.serialize_f64(v)
        } else {
            s.serialize_none()
        }
    }
}

impl<'de> Deserialize<'de> for AttributeWeights {
    /// Reads a camelCase object in its key order. Unknown keys are dropped; `null` reads as 0.
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = AttributeWeights;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object of attribute weights")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut out = AttributeWeights::new();
                while let Some(key) = map.next_key::<String>()? {
                    let value: Option<f64> = map.next_value()?;
                    if let Some(k) = AttributeKey::parse(&key) {
                        out.set(k, value.unwrap_or(0.0));
                    }
                }
                Ok(out)
            }
        }
        d.deserialize_map(V)
    }
}

/// 1 = linear weighted average (the FM27 benchmark method), 2 = weights squared so high/low weight
/// ratios matter more. Profiles saved before this option existed default to 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WeightEmphasis {
    Linear = 1,
    Squared = 2,
}

impl WeightEmphasis {
    /// The power each weight is raised to.
    #[inline]
    pub fn exponent(self) -> i32 {
        self as i32
    }
}

impl Serialize for WeightEmphasis {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u8(*self as u8)
    }
}

impl<'de> Deserialize<'de> for WeightEmphasis {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = f64::deserialize(d)?;
        if v == 1.0 {
            Ok(WeightEmphasis::Linear)
        } else if v == 2.0 {
            Ok(WeightEmphasis::Squared)
        } else {
            Err(serde::de::Error::custom(format!("emphasis must be 1 or 2, got {v}")))
        }
    }
}

/// Marks profiles seeded from a benchmark (`builtIn: "fm27"`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuiltIn {
    #[serde(rename = "fm27")]
    Fm27,
}

/// A saved weight profile (localStorage `weightProfiles`). Same JSON shape as the TypeScript object;
/// fields this version does not know are kept in `extra` and written back.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeightProfile {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub weights: AttributeWeights,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emphasis: Option<WeightEmphasis>,
    /// Set on profiles seeded from a benchmark (e.g. the FM27 role weights).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built_in: Option<BuiltIn>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl PartialEq for WeightProfile {
    fn eq(&self, o: &Self) -> bool {
        self.id == o.id
            && self.name == o.name
            && self.description == o.description
            && self.weights == o.weights
            && self.emphasis == o.emphasis
            && self.built_in == o.built_in
            && self.extra == o.extra
    }
}

/// `exportProfile`: pretty-printed JSON (two-space indent, like `JSON.stringify(p, null, 2)`).
pub fn export_profile(profile: &WeightProfile) -> String {
    serde_json::to_string_pretty(profile).unwrap_or_default()
}

/// `importProfile`: parse a profile from JSON.
pub fn import_profile(json: &str) -> Result<WeightProfile, serde_json::Error> {
    serde_json::from_str(json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_keep_order_and_shape() {
        let json =
            r#"{"id":"p","name":"Mine","weights":{"pace":3,"acceleration":2.5,"nope":1},"emphasis":2,"custom":true}"#;
        let p: WeightProfile = serde_json::from_str(json).unwrap();
        assert_eq!(p.weights.as_slice(), &[(AttributeKey::Pace, 3.0), (AttributeKey::Acceleration, 2.5)]);
        assert_eq!(p.emphasis, Some(WeightEmphasis::Squared));
        let out = serde_json::to_string(&p).unwrap();
        assert_eq!(
            out,
            r#"{"id":"p","name":"Mine","weights":{"pace":3,"acceleration":2.5},"emphasis":2,"custom":true}"#
        );
        let back = import_profile(&export_profile(&p)).unwrap();
        assert_eq!(back, p);
    }
}
