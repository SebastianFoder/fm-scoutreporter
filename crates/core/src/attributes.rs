//! FM's 47 player attributes (port of types/weights.ts, types/grouped-attributes.ts,
//! attribute-keys.ts, attribute-labels.ts and grouped-attribute-value.ts).
//!
//! The TypeScript code kept attributes as named fields and grouped copies of them. Here an
//! attribute is an [`AttributeKey`] (a small enum) and a player's values are an [`Attributes`]
//! array indexed by it: scoring a player is a walk over a 47-byte array, with no lookups by name.
//! Both serialise exactly like the TypeScript objects (camelCase keys), so stored JSON stays
//! compatible.

use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

macro_rules! attribute_keys {
    ($($variant:ident => $camel:literal),+ $(,)?) => {
        /// One of FM's 47 player attributes. The discriminant is the index into [`Attributes`].
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[repr(u8)]
        pub enum AttributeKey {
            $( #[serde(rename = $camel)] $variant ),+
        }

        impl AttributeKey {
            /// Every key, in index order (= `ALL_ATTRIBUTE_KEYS` in the TypeScript code:
            /// technical, mental, physical, goalkeeping).
            pub const ALL: [AttributeKey; ATTRIBUTE_COUNT] = [$(AttributeKey::$variant),+];

            /// The camelCase key used in JSON, storage and message ids (`"offTheBall"`).
            pub const fn as_str(self) -> &'static str {
                match self { $(AttributeKey::$variant => $camel),+ }
            }

            pub fn parse(s: &str) -> Option<AttributeKey> {
                match s { $($camel => Some(AttributeKey::$variant),)+ _ => None }
            }
        }
    };
}

pub const ATTRIBUTE_COUNT: usize = 47;

attribute_keys! {
    // technical (TECHNICAL_KEYS order)
    Corners => "corners",
    Crossing => "crossing",
    Dribbling => "dribbling",
    Finishing => "finishing",
    FirstTouch => "firstTouch",
    FreeKickTaking => "freeKickTaking",
    PenaltyTaking => "penaltyTaking",
    Heading => "heading",
    LongShots => "longShots",
    LongThrows => "longThrows",
    Marking => "marking",
    Passing => "passing",
    Tackling => "tackling",
    Technique => "technique",
    // mental
    Aggression => "aggression",
    Anticipation => "anticipation",
    Bravery => "bravery",
    Composure => "composure",
    Concentration => "concentration",
    Decisions => "decisions",
    Determination => "determination",
    Flair => "flair",
    Leadership => "leadership",
    OffTheBall => "offTheBall",
    Positioning => "positioning",
    TeamWork => "teamWork",
    Vision => "vision",
    WorkRate => "workRate",
    // physical
    Acceleration => "acceleration",
    Agility => "agility",
    Balance => "balance",
    JumpingReach => "jumpingReach",
    NaturalFitness => "naturalFitness",
    Pace => "pace",
    Stamina => "stamina",
    Strength => "strength",
    // goalkeeping
    AerialReach => "aerialReach",
    CommandOfArea => "commandOfArea",
    Communication => "communication",
    Eccentricity => "eccentricity",
    Handling => "handling",
    Kicking => "kicking",
    OneOnOnes => "oneOnOnes",
    Punching => "punching",
    Reflexes => "reflexes",
    RushingOutTendency => "rushingOutTendency",
    Throwing => "throwing",
}

impl AttributeKey {
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[inline]
    pub fn from_index(i: usize) -> AttributeKey {
        AttributeKey::ALL[i]
    }

    pub const fn group(self) -> AttributeGroup {
        match self as usize {
            0..14 => AttributeGroup::Technical,
            14..28 => AttributeGroup::Mental,
            28..36 => AttributeGroup::Physical,
            _ => AttributeGroup::Goalkeeping,
        }
    }

    /// English label, e.g. `offTheBall` -> "Off The Ball" (attribute-labels.ts). The screens use the
    /// translated FM term (`fm.attributes.<key>`); this is for logs, CSV and fallbacks.
    pub fn label(self) -> String {
        match self {
            AttributeKey::TeamWork => return "Teamwork".into(),
            AttributeKey::RushingOutTendency => return "Rushing Out".into(),
            _ => {}
        }
        let mut out = String::new();
        for (i, c) in self.as_str().chars().enumerate() {
            if i == 0 {
                out.extend(c.to_uppercase());
            } else if c.is_ascii_uppercase() {
                out.push(' ');
                out.push(c);
            } else {
                out.push(c);
            }
        }
        out
    }
}

impl fmt::Display for AttributeKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The four attribute groups FM shows (the keys of `GroupedAttributes`, minus `misc`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AttributeGroup {
    Technical,
    Mental,
    Physical,
    Goalkeeping,
}

impl AttributeGroup {
    pub const ALL: [AttributeGroup; 4] =
        [AttributeGroup::Technical, AttributeGroup::Mental, AttributeGroup::Physical, AttributeGroup::Goalkeeping];

    /// The group's keys, alphabetical by key (TECHNICAL_KEYS, MENTAL_KEYS, ... in attribute-keys.ts).
    pub fn keys(self) -> &'static [AttributeKey] {
        let all = &AttributeKey::ALL;
        match self {
            AttributeGroup::Technical => &all[0..14],
            AttributeGroup::Mental => &all[14..28],
            AttributeGroup::Physical => &all[28..36],
            AttributeGroup::Goalkeeping => &all[36..47],
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            AttributeGroup::Technical => "technical",
            AttributeGroup::Mental => "mental",
            AttributeGroup::Physical => "physical",
            AttributeGroup::Goalkeeping => "goalkeeping",
        }
    }
}

pub const TECHNICAL_KEYS: &[AttributeKey] = AttributeGroup::Technical.keys_const();
pub const MENTAL_KEYS: &[AttributeKey] = AttributeGroup::Mental.keys_const();
pub const PHYSICAL_KEYS: &[AttributeKey] = AttributeGroup::Physical.keys_const();
pub const GOALKEEPING_KEYS: &[AttributeKey] = AttributeGroup::Goalkeeping.keys_const();
pub const ALL_ATTRIBUTE_KEYS: &[AttributeKey] = &AttributeKey::ALL;

impl AttributeGroup {
    const fn keys_const(self) -> &'static [AttributeKey] {
        let all: &'static [AttributeKey; ATTRIBUTE_COUNT] = &AttributeKey::ALL;
        let (start, end) = match self {
            AttributeGroup::Technical => (0, 14),
            AttributeGroup::Mental => (14, 28),
            AttributeGroup::Physical => (28, 36),
            AttributeGroup::Goalkeeping => (36, 47),
        };
        all.split_at(end).0.split_at(start).1
    }
}

/// A value per attribute (player attributes, projected attributes, weights...), indexed by
/// [`AttributeKey`]. Serialises as a camelCase object, like `Record<AttributeKey, T>`.
#[derive(Clone, Copy, PartialEq)]
pub struct AttrMap<T>(pub [T; ATTRIBUTE_COUNT]);

impl<T: Copy + Default> Default for AttrMap<T> {
    fn default() -> Self {
        AttrMap([T::default(); ATTRIBUTE_COUNT])
    }
}

impl<T> std::ops::Index<AttributeKey> for AttrMap<T> {
    type Output = T;
    #[inline]
    fn index(&self, k: AttributeKey) -> &T {
        &self.0[k as usize]
    }
}

impl<T> std::ops::IndexMut<AttributeKey> for AttrMap<T> {
    #[inline]
    fn index_mut(&mut self, k: AttributeKey) -> &mut T {
        &mut self.0[k as usize]
    }
}

impl<T: Copy> AttrMap<T> {
    pub fn iter(&self) -> impl Iterator<Item = (AttributeKey, T)> + '_ {
        AttributeKey::ALL.iter().map(move |&k| (k, self.0[k as usize]))
    }
}

impl<T: fmt::Debug + Copy> fmt::Debug for AttrMap<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.iter().map(|(k, v)| (k.as_str(), v))).finish()
    }
}

impl<T: Serialize + Copy> Serialize for AttrMap<T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut m = s.serialize_map(Some(ATTRIBUTE_COUNT))?;
        for (k, v) in self.iter() {
            m.serialize_entry(k.as_str(), &v)?;
        }
        m.end()
    }
}

impl<'de, T: Deserialize<'de> + Copy + Default> Deserialize<'de> for AttrMap<T> {
    /// Reads a camelCase object; unknown keys are ignored (so it also works under
    /// `#[serde(flatten)]`), missing ones stay at the default.
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de> + Copy + Default> Visitor<'de> for V<T> {
            type Value = AttrMap<T>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object of attribute values")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut out = AttrMap::<T>::default();
                while let Some(key) = map.next_key::<String>()? {
                    match AttributeKey::parse(&key) {
                        Some(k) => out[k] = map.next_value()?,
                        None => {
                            map.next_value::<serde::de::IgnoredAny>()?;
                        }
                    }
                }
                Ok(out)
            }
        }
        d.deserialize_map(V(std::marker::PhantomData))
    }
}

/// A player's attribute values (whole numbers, 0 to 20; 0 = unknown).
pub type Attributes = AttrMap<u8>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_partition_all_keys() {
        assert_eq!(TECHNICAL_KEYS.len(), 14);
        assert_eq!(MENTAL_KEYS.len(), 14);
        assert_eq!(PHYSICAL_KEYS.len(), 8);
        assert_eq!(GOALKEEPING_KEYS.len(), 11);
        for k in AttributeKey::ALL {
            assert!(k.group().keys().contains(&k));
            assert_eq!(AttributeKey::parse(k.as_str()), Some(k));
        }
    }

    #[test]
    fn labels() {
        assert_eq!(AttributeKey::OffTheBall.label(), "Off The Ball");
        assert_eq!(AttributeKey::TeamWork.label(), "Teamwork");
        assert_eq!(AttributeKey::RushingOutTendency.label(), "Rushing Out");
    }

    #[test]
    fn attr_map_json_round_trip() {
        let mut a = Attributes::default();
        a[AttributeKey::Pace] = 17;
        let json = serde_json::to_string(&a).unwrap();
        assert!(json.contains("\"pace\":17"));
        let back: Attributes = serde_json::from_str(&json).unwrap();
        assert_eq!(back, a);
    }
}
