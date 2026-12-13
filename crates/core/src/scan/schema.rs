//! A desktop scan (port of scan/schema.ts): the records the reader (reader/,
//! ScoutReporter.Reader.exe) writes, schema "scoutreporter-scan" version 2 (a lines file, one record
//! per line; see packages/core/scan/README.md), which the desktop app keeps as a scan database. Money
//! is in GBP (FM's internal currency), dates are ISO yyyy-mm-dd, attributes are 1..20.
//!
//! The JSON shapes match the TypeScript types exactly. The keyed value maps (attributes, hidden
//! attributes, positions) are fixed arrays here, one slot per known key, `None` for a key the record
//! does not have; they serialise as objects holding only the present keys, like the TypeScript
//! records. Keys the app does not know are dropped when read.

use crate::attributes::{ATTRIBUTE_COUNT, AttributeKey};
use crate::scan::db_schema::{HIDDEN_KEYS, POSITION_KEYS, STAFF_ATTRIBUTE_KEYS};
use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

pub use crate::scan_scope::ScanScope;

pub const SCAN_SCHEMA: &str = "scoutreporter-scan";
pub const SCAN_SCHEMA_VERSION: u32 = 2;

/// Serde helpers shared by the scan and bridge types.
pub(crate) mod serde_util {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn is_false(b: &bool) -> bool {
        !*b
    }

    /// A number as JavaScript's JSON.stringify writes it: whole numbers without ".0".
    pub fn js_number<S: Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
        if v.fract() == 0.0 && v.abs() < 9.007e15 {
            s.serialize_i64(*v as i64)
        } else {
            s.serialize_f64(*v)
        }
    }

    /// `name?: T | null`: absent (outer None), null (Some(None)) or a value.
    pub mod double_option {
        use super::*;

        pub fn serialize<T: serde::Serialize, S: Serializer>(v: &Option<Option<T>>, s: S) -> Result<S::Ok, S::Error> {
            match v {
                Some(inner) => serde::Serialize::serialize(inner, s),
                None => s.serialize_none(),
            }
        }

        pub fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
            Option::<T>::deserialize(d).map(Some)
        }
    }
}

use serde_util::{is_false, js_number};

/// Which part of FM's database a scan read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScanDatabase {
    #[default]
    Men,
    Women,
    Both,
}

impl ScanDatabase {
    pub const fn as_str(self) -> &'static str {
        match self {
            ScanDatabase::Men => "men",
            ScanDatabase::Women => "women",
            ScanDatabase::Both => "both",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GameDateSource {
    /// FM's own current date.
    Game,
    /// A match date of the managed team near today (older readers, or when FM's date is not found).
    Schedule,
    #[default]
    None,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanMeta {
    /// When the scan ran (UTC, ISO 8601).
    pub scanned_at: String,
    pub reader_version: String,
    /// "FM27" or "FM26": the memory layout used.
    pub game: String,
    /// game_plugin.dll file version, None when unreadable.
    pub game_version: Option<String>,
    /// The versions the offsets are verified on, for display only: "27.0, 27.1" (or "26.3"). Scans
    /// from older readers hold the single pinned version ("27.0"). Use `version_ok` to check.
    pub supported_version: String,
    /// False when the game version differs from the pinned one: the data may be wrong.
    pub version_ok: bool,
    /// In-game date (FM's own date; older scans: a match date near it), None when not found.
    pub game_date: Option<String>,
    pub game_date_source: GameDateSource,
    pub game_year: i32,
    pub manager: Option<String>,
    pub my_club: Option<String>,
    pub database: ScanDatabase,
    /// Always "GBP".
    pub currency: String,
    /// Share of FM's memory that could not be read (0..1).
    #[serde(serialize_with = "js_number")]
    pub unread_fraction: f64,
    /// Players in the result of FM's Player Search at scan time, after its filters (for example
    /// "Player's interest"); each has `in_search`. 0 or None: no search result was found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search_players: Option<u32>,
    /// The same for FM's Staff Search.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search_staff: Option<u32>,
    /// Search: the reader kept only the people in FM's search result, plus your own club (playing
    /// there, or owned by it and out on loan). Club: the managed club only. Full or None: the whole
    /// database.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<ScanScope>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanPersonality {
    pub ambition: Option<u8>,
    pub loyalty: Option<u8>,
    pub professionalism: Option<u8>,
    pub adaptability: Option<u8>,
    pub pressure: Option<u8>,
    pub sportsmanship: Option<u8>,
    pub temperament: Option<u8>,
    pub controversy: Option<u8>,
}

impl ScanPersonality {
    /// The values in [`crate::scan::db_schema::PERSONALITY_KEYS`] order.
    pub fn values(&self) -> [Option<u8>; 8] {
        [
            self.ambition,
            self.loyalty,
            self.professionalism,
            self.adaptability,
            self.pressure,
            self.sportsmanship,
            self.temperament,
            self.controversy,
        ]
    }

    /// From values in [`crate::scan::db_schema::PERSONALITY_KEYS`] order.
    pub fn from_values(v: [Option<u8>; 8]) -> Self {
        ScanPersonality {
            ambition: v[0],
            loyalty: v[1],
            professionalism: v[2],
            adaptability: v[3],
            pressure: v[4],
            sportsmanship: v[5],
            temperament: v[6],
            controversy: v[7],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanReputation {
    pub current: i32,
    pub world: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanFoot {
    pub left: u8,
    pub right: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanTransferStatus {
    pub listed: bool,
    pub loan_listed: bool,
    pub not_for_sale: bool,
    pub set_for_release: bool,
}

impl ScanTransferStatus {
    /// The database's bit flags: 1 listed, 2 loan listed, 4 not for sale, 8 set for release.
    pub fn flags(&self) -> i64 {
        (self.listed as i64) | (self.loan_listed as i64) << 1 | (self.not_for_sale as i64) << 2 | (self.set_for_release as i64) << 3
    }

    pub fn from_flags(f: i64) -> Self {
        ScanTransferStatus { listed: f & 1 != 0, loan_listed: f & 2 != 0, not_for_sale: f & 4 != 0, set_for_release: f & 8 != 0 }
    }
}

/// FM's position ratings (1..20) by position, in [`POSITION_KEYS`] order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum ScanPositionKey {
    GK,
    SW,
    DL,
    DC,
    DR,
    DM,
    ML,
    MC,
    MR,
    AML,
    AMC,
    AMR,
    ST,
    WBL,
    WBR,
}

impl ScanPositionKey {
    pub const ALL: [ScanPositionKey; 15] = {
        use ScanPositionKey::*;
        [GK, SW, DL, DC, DR, DM, ML, MC, MR, AML, AMC, AMR, ST, WBL, WBR]
    };

    pub const fn as_str(self) -> &'static str {
        POSITION_KEYS[self as usize]
    }

    pub fn parse(s: &str) -> Option<Self> {
        POSITION_KEYS.iter().position(|k| *k == s).map(|i| Self::ALL[i])
    }
}

const fn attribute_names() -> [&'static str; ATTRIBUTE_COUNT] {
    let mut out = [""; ATTRIBUTE_COUNT];
    let mut i = 0;
    while i < ATTRIBUTE_COUNT {
        out[i] = AttributeKey::ALL[i].as_str();
        i += 1;
    }
    out
}

/// The player attribute names in [`AttributeKey`] index order.
pub const ATTRIBUTE_NAMES: [&str; ATTRIBUTE_COUNT] = attribute_names();

macro_rules! keyed_values {
    ($(#[$doc:meta])* $name:ident, $n:expr, $keys:expr) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name(pub [Option<u8>; $n]);

        impl Default for $name {
            fn default() -> Self {
                $name([None; $n])
            }
        }

        impl $name {
            /// The key names, in slot order.
            pub const KEYS: [&'static str; $n] = $keys;

            /// The slot of a key name.
            pub fn slot(key: &str) -> Option<usize> {
                Self::KEYS.iter().position(|k| *k == key)
            }

            /// The value of a key by name, None when absent or unknown.
            pub fn get_by_name(&self, key: &str) -> Option<u8> {
                Self::slot(key).and_then(|i| self.0[i])
            }

            /// Set a key by name; unknown keys are ignored (returns false).
            pub fn set_by_name(&mut self, key: &str, value: Option<u8>) -> bool {
                match Self::slot(key) {
                    Some(i) => {
                        self.0[i] = value;
                        true
                    }
                    None => false,
                }
            }

            /// The present (key, value) pairs, in slot order.
            pub fn iter(&self) -> impl Iterator<Item = (&'static str, u8)> + '_ {
                self.0.iter().enumerate().filter_map(|(i, v)| v.map(|v| (Self::KEYS[i], v)))
            }

            /// Number of present keys.
            pub fn len(&self) -> usize {
                self.0.iter().filter(|v| v.is_some()).count()
            }

            pub fn is_empty(&self) -> bool {
                self.0.iter().all(|v| v.is_none())
            }

            /// From (key, value) pairs; unknown keys are ignored.
            pub fn from_pairs<'a>(pairs: impl IntoIterator<Item = (&'a str, u8)>) -> Self {
                let mut out = Self::default();
                for (k, v) in pairs {
                    out.set_by_name(k, Some(v));
                }
                out
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_map().entries(self.iter()).finish()
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                let mut m = s.serialize_map(Some(self.len()))?;
                for (k, v) in self.iter() {
                    m.serialize_entry(k, &v)?;
                }
                m.end()
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct V;
                impl<'de> Visitor<'de> for V {
                    type Value = $name;
                    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                        f.write_str("an object of 1..20 values")
                    }
                    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<$name, A::Error> {
                        let mut out = $name::default();
                        while let Some(key) = map.next_key::<std::borrow::Cow<'de, str>>()? {
                            match $name::slot(&key) {
                                Some(i) => out.0[i] = map.next_value::<Option<u8>>()?,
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
    };
}

keyed_values!(
    /// Visible player attributes (0..20), slots in [`AttributeKey`] order, keyed like the app's
    /// PlayerAttributes (teamWork, freeKickTaking...).
    ScanAttributes,
    ATTRIBUTE_COUNT,
    ATTRIBUTE_NAMES
);
keyed_values!(
    /// FM's position ratings (1..20), slots in [`ScanPositionKey`] order. Missing means 0.
    ScanPositions,
    15,
    POSITION_KEYS
);
keyed_values!(
    /// Hidden attributes 1..20: dirtiness, consistency, importantMatches, injuryProneness,
    /// versatility (slots in [`HIDDEN_KEYS`] order).
    ScanHidden,
    5,
    HIDDEN_KEYS
);
keyed_values!(
    /// Staff attributes 1..20, keyed like the app's StaffAttributeKey (slots in
    /// [`STAFF_ATTRIBUTE_KEYS`] order).
    ScanStaffAttributes,
    22,
    STAFF_ATTRIBUTE_KEYS
);

impl ScanAttributes {
    #[inline]
    pub fn get(&self, k: AttributeKey) -> Option<u8> {
        self.0[k.index()]
    }

    /// The value, 0 when missing.
    #[inline]
    pub fn value(&self, k: AttributeKey) -> u8 {
        self.0[k.index()].unwrap_or(0)
    }

    #[inline]
    pub fn set(&mut self, k: AttributeKey, v: Option<u8>) {
        self.0[k.index()] = v;
    }
}

impl ScanPositions {
    #[inline]
    pub fn get(&self, k: ScanPositionKey) -> Option<u8> {
        self.0[k as usize]
    }

    /// The rating, 0 when missing.
    #[inline]
    pub fn value(&self, k: ScanPositionKey) -> u8 {
        self.0[k as usize].unwrap_or(0)
    }

    #[inline]
    pub fn set(&mut self, k: ScanPositionKey, v: Option<u8>) {
        self.0[k as usize] = v;
    }
}

/// A scanned player. The person fields are shared with [`ScanStaff`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanPlayer {
    pub uid: i64,
    pub name: String,
    pub birth_date: Option<String>,
    pub age: Option<u16>,
    pub nationality: Option<String>,
    /// FM's nation id, language independent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nation_id: Option<i64>,
    /// Serialised only when true.
    #[serde(default, skip_serializing_if = "is_false")]
    pub female: bool,
    pub club: Option<String>,
    pub division: Option<String>,
    /// The club's reputation (about 0..10000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub club_reputation: Option<i32>,
    /// Only when true: in the result of FM's player or staff search at scan time.
    #[serde(default, skip_serializing_if = "is_false")]
    pub in_search: bool,
    pub ca: i16,
    pub pa: i16,
    /// GBP per week.
    pub wage: Option<i64>,
    pub contract_expires: Option<String>,
    pub personality: ScanPersonality,
    pub reputation: ScanReputation,
    /// The club holding the contract, only when it differs from `club` (a loan).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_club: Option<String>,
    /// 0 = first team, ~3 = reserves, 10+ = youth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_type: Option<i32>,
    pub positions: ScanPositions,
    pub foot: ScanFoot,
    pub height: Option<i32>,
    /// FM's transfer value, GBP.
    pub value: Option<i64>,
    pub asking_price: Option<i64>,
    pub transfer_status: ScanTransferStatus,
    /// Visible attributes.
    pub attributes: ScanAttributes,
    /// Hidden attributes.
    pub hidden: ScanHidden,
}

/// A scanned staff member.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanStaff {
    pub uid: i64,
    pub name: String,
    pub birth_date: Option<String>,
    pub age: Option<u16>,
    pub nationality: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nation_id: Option<i64>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub female: bool,
    pub club: Option<String>,
    pub division: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub club_reputation: Option<i32>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub in_search: bool,
    pub ca: i16,
    pub pa: i16,
    pub wage: Option<i64>,
    pub contract_expires: Option<String>,
    pub personality: ScanPersonality,
    pub reputation: ScanReputation,
    /// Current job (English), None without a contract.
    pub job: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_id: Option<i64>,
    /// Job groups (0..14, see [`JOB_GROUPS`]) with the top preference score; empty without a clear
    /// preference.
    pub preferred_jobs: Vec<u8>,
    /// All 15 preference scores (1..20), None when unreadable.
    pub job_preferences: Option<Vec<u8>>,
    pub attributes: ScanStaffAttributes,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanFile {
    /// Always [`SCAN_SCHEMA`].
    pub schema: String,
    pub schema_version: u32,
    pub meta: ScanMeta,
    pub players: Vec<ScanPlayer>,
    pub staff: Vec<ScanStaff>,
}

/// FM's job preference groups, by index, as the preferred job names the app knows.
pub const JOB_GROUPS: [&str; 15] = [
    "Manager",
    "Assistant Manager",
    "Coach",
    "Physio",
    "Scout",
    "Goalkeeping Coach",
    "Fitness Coach",
    "",
    "Director",
    "Director of Football",
    "Head of Youth Development",
    "Loan Manager",
    "Performance Analyst",
    "Sports Scientist",
    "Technical Director",
];

/// The message for a scan format version this app cannot read.
pub fn unsupported_version_message(version: &serde_json::Value) -> String {
    let shown = match version {
        serde_json::Value::Null => "null".to_string(),
        serde_json::Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    format!("Scan format version {shown} is not supported (expected {SCAN_SCHEMA_VERSION}).")
}

/// Errs when `value` is not a scan this version of the app can read (`assertScanFile`).
pub fn assert_scan_file(value: &serde_json::Value) -> Result<(), String> {
    let Some(v) = value.as_object().filter(|v| v.get("schema").and_then(|s| s.as_str()) == Some(SCAN_SCHEMA)) else {
        return Err("Not a Scout Reporter scan file.".into());
    };
    let version = v.get("schemaVersion").unwrap_or(&serde_json::Value::Null);
    if version.as_u64() != Some(SCAN_SCHEMA_VERSION as u64) {
        let shown = if v.contains_key("schemaVersion") { version.clone() } else { serde_json::Value::String("undefined".into()) };
        return Err(unsupported_version_message(&shown));
    }
    let meta_ok = v.get("meta").is_some_and(|m| !m.is_null() && m != &serde_json::Value::Bool(false));
    if !meta_ok || !v.get("players").is_some_and(|p| p.is_array()) || !v.get("staff").is_some_and(|s| s.is_array()) {
        return Err("The scan file is incomplete.".into());
    }
    Ok(())
}

/// Parse a whole-file JSON scan (the sample scan), checking it with [`assert_scan_file`].
pub fn parse_scan_file(json: &str) -> Result<ScanFile, String> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|_| "Not a Scout Reporter scan file.".to_string())?;
    assert_scan_file(&value)?;
    serde_json::from_value(value).map_err(|e| format!("The scan file is incomplete: {e}."))
}
