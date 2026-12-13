//! FM26 staff attributes (port of staff/staff-attributes.ts). FM26 shows staff attributes as words
//! instead of 1-20 numbers; each word covers a fixed range on the old scale (community-mapped against
//! FM24): Unsuited 1-3, Reasonable 4-6, Competent 7-9, Average 10-11, Good 12-14, Very Good 15-17,
//! Outstanding 18-19, Elite 20.

use crate::util::{js_round, js_trim};
use crate::weights::JsNumber;
use serde::de::{MapAccess, Visitor};
use serde::ser::{SerializeMap, SerializeStruct};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

macro_rules! staff_keys {
    ($($variant:ident => $camel:literal),+ $(,)?) => {
        /// A staff attribute. The discriminant is the index into [`STAFF_ATTRIBUTES`].
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum StaffAttributeKey {
            $( #[serde(rename = $camel)] $variant ),+
        }

        impl StaffAttributeKey {
            pub const ALL: [StaffAttributeKey; STAFF_ATTRIBUTE_COUNT] = [$(StaffAttributeKey::$variant),+];

            /// The camelCase key ("judgingCurrentAbility").
            pub const fn as_str(self) -> &'static str {
                match self { $(StaffAttributeKey::$variant => $camel),+ }
            }

            pub fn parse(s: &str) -> Option<StaffAttributeKey> {
                match s { $($camel => Some(StaffAttributeKey::$variant),)+ _ => None }
            }
        }
    };
}

pub const STAFF_ATTRIBUTE_COUNT: usize = 22;

staff_keys! {
    Attacking => "attacking",
    Defending => "defending",
    Fitness => "fitness",
    Goalkeeping => "goalkeeping",
    Possession => "possession",
    SetPieces => "setPieces",
    TacticalCoaching => "tacticalCoaching",
    Technical => "technical",
    WorkingWithYoungsters => "workingWithYoungsters",
    Adaptability => "adaptability",
    Determination => "determination",
    Authority => "authority",
    ManManagement => "manManagement",
    Motivating => "motivating",
    JudgingCurrentAbility => "judgingCurrentAbility",
    JudgingPotentialAbility => "judgingPotentialAbility",
    JudgingStaffAbility => "judgingStaffAbility",
    Negotiating => "negotiating",
    TacticalKnowledge => "tacticalKnowledge",
    AnalysingData => "analysingData",
    Physiotherapy => "physiotherapy",
    SportsScience => "sportsScience",
}

impl StaffAttributeKey {
    pub fn def(self) -> &'static StaffAttributeDef {
        &STAFF_ATTRIBUTES[self as usize]
    }
}

impl fmt::Display for StaffAttributeKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StaffAttributeGroup {
    Coaching,
    Mental,
    Knowledge,
    Medical,
}

pub const STAFF_ATTRIBUTE_GROUPS: [StaffAttributeGroup; 4] = [
    StaffAttributeGroup::Coaching,
    StaffAttributeGroup::Mental,
    StaffAttributeGroup::Knowledge,
    StaffAttributeGroup::Medical,
];

#[derive(Debug, PartialEq)]
pub struct StaffAttributeDef {
    pub key: StaffAttributeKey,
    /// Column abbreviation as the Staff view prints it.
    pub abbr: &'static str,
    pub label: &'static str,
    pub group: StaffAttributeGroup,
    /// Normalised headers (lowercase, letters and digits only) that map to this attribute.
    pub headers: &'static [&'static str],
}

const fn def(
    key: StaffAttributeKey,
    abbr: &'static str,
    label: &'static str,
    group: StaffAttributeGroup,
    headers: &'static [&'static str],
) -> StaffAttributeDef {
    StaffAttributeDef { key, abbr, label, group, headers }
}

/// Display order: grouped like FM's staff profile.
pub static STAFF_ATTRIBUTES: [StaffAttributeDef; STAFF_ATTRIBUTE_COUNT] = {
    use StaffAttributeGroup::*;
    use StaffAttributeKey as K;
    [
        def(K::Attacking, "Att", "Attacking", Coaching, &["att", "attacking"]),
        def(K::Defending, "Def", "Defending", Coaching, &["def", "defending"]),
        def(K::Fitness, "Fit", "Fitness", Coaching, &["fit", "fitness"]),
        def(K::Goalkeeping, "GK", "Goalkeeping", Coaching, &["gk", "goalkeeping", "goalkeepers", "goalkeeper"]),
        def(K::Possession, "Pos", "Possession", Coaching, &["pos", "possession"]),
        def(K::SetPieces, "Set", "Set pieces", Coaching, &["set", "setpieces"]),
        def(K::TacticalCoaching, "TCo", "Tactical", Coaching, &["tco", "tactical"]),
        def(K::Technical, "Tec", "Technical", Coaching, &["tec", "technical"]),
        def(
            K::WorkingWithYoungsters,
            "Yng",
            "Working with youngsters",
            Coaching,
            &["yng", "workingwithyoungsters", "youngsters"],
        ),
        def(K::Adaptability, "Ada", "Adaptability", Mental, &["ada", "adaptability"]),
        def(K::Determination, "Det", "Determination", Mental, &["det", "determination"]),
        def(
            K::Authority,
            "Auth",
            "Authority (discipline)",
            Mental,
            &["auth", "authority", "levelofdiscipline", "discipline", "dis"],
        ),
        def(K::ManManagement, "Mgm", "People management", Mental, &["mgm", "manmanagement", "peoplemanagement", "mm"]),
        def(K::Motivating, "Mot", "Motivating", Mental, &["mot", "motivating"]),
        def(
            K::JudgingCurrentAbility,
            "JCA",
            "Judging current ability",
            Knowledge,
            &["jca", "judgingcurrentability", "judgingplayerability"],
        ),
        def(
            K::JudgingPotentialAbility,
            "JPA",
            "Judging potential ability",
            Knowledge,
            &["jpa", "judgingpotentialability", "judgingplayerpotential", "jpp"],
        ),
        def(
            K::JudgingStaffAbility,
            "Jud SA",
            "Judging staff ability",
            Knowledge,
            &["judsa", "jsa", "judgingstaffability"],
        ),
        def(K::Negotiating, "Neg", "Negotiating", Knowledge, &["neg", "negotiating"]),
        def(K::TacticalKnowledge, "Tct", "Tactical knowledge", Knowledge, &["tct", "tacticalknowledge"]),
        def(K::AnalysingData, "Ana D", "Analysing data", Knowledge, &["anad", "analysingdata", "analyzingdata", "dat"]),
        def(K::Physiotherapy, "Phy", "Physiotherapy", Medical, &["phy", "physiotherapy", "physio"]),
        def(K::SportsScience, "SpS", "Sports science", Medical, &["sps", "sportsscience"]),
    ]
};

#[derive(Debug, PartialEq)]
pub struct StaffRatingBand {
    /// "Unsuited", "Reasonable", "Competent", "Average", "Good", "Very Good", "Outstanding" or "Elite".
    pub word: &'static str,
    /// Compact form for dense table cells.
    pub short: &'static str,
    pub min: u8,
    pub max: u8,
    /// Midpoint of the range, used for scoring.
    pub value: f64,
}

impl Serialize for StaffRatingBand {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut st = s.serialize_struct("StaffRatingBand", 5)?;
        st.serialize_field("word", self.word)?;
        st.serialize_field("short", self.short)?;
        st.serialize_field("min", &self.min)?;
        st.serialize_field("max", &self.max)?;
        st.serialize_field("value", &JsNumber(self.value))?;
        st.end()
    }
}

/// Worst first.
pub static STAFF_RATING_BANDS: [StaffRatingBand; 8] = [
    StaffRatingBand { word: "Unsuited", short: "Uns", min: 1, max: 3, value: 2.0 },
    StaffRatingBand { word: "Reasonable", short: "Rea", min: 4, max: 6, value: 5.0 },
    StaffRatingBand { word: "Competent", short: "Com", min: 7, max: 9, value: 8.0 },
    StaffRatingBand { word: "Average", short: "Avg", min: 10, max: 11, value: 10.5 },
    StaffRatingBand { word: "Good", short: "Good", min: 12, max: 14, value: 13.0 },
    StaffRatingBand { word: "Very Good", short: "VG", min: 15, max: 17, value: 16.0 },
    StaffRatingBand { word: "Outstanding", short: "Outs", min: 18, max: 19, value: 18.5 },
    StaffRatingBand { word: "Elite", short: "Elite", min: 20, max: 20, value: 20.0 },
];

/// A parsed staff attribute: the band it falls in and the 1-20 value used for scoring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaffRating {
    pub band: &'static StaffRatingBand,
    /// Exact value when the export had a number; the band midpoint when it had a word.
    pub value: f64,
    /// True when the export gave an exact 1-20 number rather than a word.
    pub exact: bool,
}

impl Serialize for StaffRating {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut st = s.serialize_struct("StaffRating", 3)?;
        st.serialize_field("band", self.band)?;
        st.serialize_field("value", &JsNumber(self.value))?;
        st.serialize_field("exact", &self.exact)?;
        st.end()
    }
}

impl<'de> Deserialize<'de> for StaffRating {
    /// Reads `{ band: { word, ... }, value, exact }`; the band is looked up by its word (or the value).
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct RawBand {
            #[serde(default)]
            word: String,
        }
        #[derive(Deserialize)]
        struct Raw {
            band: Option<RawBand>,
            value: f64,
            #[serde(default)]
            exact: bool,
        }
        let raw = Raw::deserialize(d)?;
        let band = raw.band.and_then(|b| band_by_word(&b.word)).unwrap_or_else(|| band_for_value(raw.value));
        Ok(StaffRating { band, value: raw.value, exact: raw.exact })
    }
}

fn band_by_word(word: &str) -> Option<&'static StaffRatingBand> {
    let key: String = word.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect();
    STAFF_RATING_BANDS
        .iter()
        .find(|b| b.word.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).eq(key.chars()))
}

/// Band a 1-20 value falls in (values are rounded first).
pub fn band_for_value(value: f64) -> &'static StaffRatingBand {
    let v = js_round(value).clamp(1.0, 20.0);
    STAFF_RATING_BANDS.iter().find(|b| v >= b.min as f64 && v <= b.max as f64).unwrap_or(&STAFF_RATING_BANDS[0])
}

/// Parse an FM26 word ("Very Good") or a 1-20 number (older FMs). None when blank or unknown ("-").
pub fn parse_staff_rating(raw: Option<&str>) -> Option<StaffRating> {
    let t = js_trim(raw?);
    if t.is_empty() {
        return None;
    }
    if let Some(band) = band_by_word(t) {
        return Some(StaffRating { band, value: band.value, exact: false });
    }
    let (int, frac) = match t.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (t, None),
    };
    let numeric = !int.is_empty()
        && int.bytes().all(|b| b.is_ascii_digit())
        && frac.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()));
    if numeric {
        let n: f64 = t.parse().ok()?;
        if (1.0..=20.0).contains(&n) {
            return Some(StaffRating { band: band_for_value(n), value: n, exact: true });
        }
    }
    None
}

/// "Good (12–14)" / "15 (Very Good)" for tooltips.
pub fn describe_rating(r: &StaffRating) -> String {
    if r.exact {
        return format!("{} ({})", crate::util::js_number_string(r.value), r.band.word);
    }
    if r.band.min == r.band.max {
        format!("{} ({})", r.band.word, r.band.min)
    } else {
        format!("{} ({}\u{2013}{})", r.band.word, r.band.min, r.band.max)
    }
}

/// A staff member's ratings, one per attribute (None when the export left it out or hid it).
/// Serialises as an object with every key, in [`STAFF_ATTRIBUTES`] order (`null` for None).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StaffAttributes(pub [Option<StaffRating>; STAFF_ATTRIBUTE_COUNT]);

impl std::ops::Index<StaffAttributeKey> for StaffAttributes {
    type Output = Option<StaffRating>;
    fn index(&self, k: StaffAttributeKey) -> &Option<StaffRating> {
        &self.0[k as usize]
    }
}

impl std::ops::IndexMut<StaffAttributeKey> for StaffAttributes {
    fn index_mut(&mut self, k: StaffAttributeKey) -> &mut Option<StaffRating> {
        &mut self.0[k as usize]
    }
}

impl StaffAttributes {
    pub fn iter(&self) -> impl Iterator<Item = (StaffAttributeKey, Option<&StaffRating>)> + '_ {
        StaffAttributeKey::ALL.iter().map(move |&k| (k, self.0[k as usize].as_ref()))
    }
}

impl Serialize for StaffAttributes {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut m = s.serialize_map(Some(STAFF_ATTRIBUTE_COUNT))?;
        for k in StaffAttributeKey::ALL {
            m.serialize_entry(k.as_str(), &self.0[k as usize])?;
        }
        m.end()
    }
}

impl<'de> Deserialize<'de> for StaffAttributes {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = StaffAttributes;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object of staff ratings")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut out = StaffAttributes::default();
                while let Some(key) = map.next_key::<String>()? {
                    match StaffAttributeKey::parse(&key) {
                        Some(k) => out[k] = map.next_value()?,
                        None => {
                            map.next_value::<serde::de::IgnoredAny>()?;
                        }
                    }
                }
                Ok(out)
            }
        }
        d.deserialize_map(V)
    }
}
