//! Imports that did not come from a CSV: already-parsed records, for example from a desktop scan
//! (port of storage/stored-records.ts). They are stored in the import store (IndexedDB) next to, and
//! under the same keys as, CSV imports. The JSON shapes match the TypeScript objects.

use crate::player::PlayerAttributes;
pub use crate::scan_scope::ScanScope;
use crate::staff::staff_attributes::StaffAttributeKey;
use crate::staff::staff_parser::StaffMember;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportSourceKind {
    #[default]
    Scan,
}

/// Where a records import came from, for labels ("Scan of 14 Aug 2027").
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSource {
    #[serde(default)]
    pub kind: ImportSourceKind,
    #[serde(default)]
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scanned_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_date: Option<String>,
    /// How many the whole scan had, when only part of it was loaded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
    /// Size of FM's search result, when only people from it (plus your club) were loaded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<u64>,
    /// Your club in the save the scan came from (for "show my club" on the staff list).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub my_club: Option<String>,
    /// Only the managed club was loaded from the stored scan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub club_only: Option<bool>,
    /// Unique IDs of players your club owns who are out on loan elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loaned_out: Option<Vec<String>>,
    /// "FM27" / "FM26", from the scan. With `manager` and `database`, it names the career.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manager: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub database: Option<String>,
    /// The part of the save that the scan itself holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scan_scope: Option<ScanScope>,
    /// The bundled sample scan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample: Option<bool>,
    /// False when the game version was not one the reader is verified on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_ok: Option<bool>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CsvOriginKind {
    #[default]
    Csv,
    Sample,
}

/// Where a CSV import came from. Stored next to the import (in localStorage), because the import
/// itself is just the CSV text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvOrigin {
    pub kind: CsvOriginKind,
    /// File name, or the fixture name for the sample.
    pub name: String,
    /// ISO time of the import.
    pub imported_at: String,
    /// The career this CSV belongs to, named by the user ("Default" until then). FM player IDs repeat
    /// across saves, so shortlists are kept per career.
    pub career: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecordsKind {
    #[default]
    Records,
}

/// `{ kind: "records", version: 1, source, players }`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StoredPlayerRecords {
    pub kind: RecordsKind,
    pub version: u32,
    pub source: ImportSource,
    pub players: Vec<PlayerAttributes>,
}

/// `{ kind: "records", version: 1, source, staff, columns }`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StoredStaffRecords {
    pub kind: RecordsKind,
    pub version: u32,
    pub source: ImportSource,
    pub staff: Vec<StaffMember>,
    pub columns: Vec<StaffAttributeKey>,
}

impl StoredPlayerRecords {
    pub fn new(source: ImportSource, players: Vec<PlayerAttributes>) -> Self {
        StoredPlayerRecords { kind: RecordsKind::Records, version: 1, source, players }
    }
}

impl StoredStaffRecords {
    pub fn new(source: ImportSource, staff: Vec<StaffMember>, columns: Vec<StaffAttributeKey>) -> Self {
        StoredStaffRecords { kind: RecordsKind::Records, version: 1, source, staff, columns }
    }
}

fn is_records(value: &serde_json::Value) -> bool {
    value.get("kind").and_then(|k| k.as_str()) == Some("records")
        && value.get("version").and_then(|v| v.as_f64()) == Some(1.0)
        && value.get("source").is_some_and(|s| s.is_object() || s.is_array() || s.is_null())
}

/// A stored value that is a player records import.
pub fn is_stored_player_records(value: &serde_json::Value) -> bool {
    is_records(value) && value.get("players").is_some_and(|p| p.is_array())
}

/// A stored value that is a staff records import.
pub fn is_stored_staff_records(value: &serde_json::Value) -> bool {
    is_records(value)
        && value.get("staff").is_some_and(|p| p.is_array())
        && value.get("columns").is_some_and(|p| p.is_array())
}
