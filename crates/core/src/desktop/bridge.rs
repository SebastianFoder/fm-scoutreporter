//! The data the desktop app's screens and its native side exchange (port of desktop/bridge.ts):
//! stored scans, what to load from them, Growth queries, settings, scan progress and outcomes, and
//! the update state. The JSON shapes match the TypeScript types (settings.json and the snapshot
//! index.json stay compatible). The IPC channel names and the JS bridge interface are not ported.

use crate::desktop::releases::DesktopRelease;
use crate::scan::growth::{GrowthSort, PlayerGrowth, SortDir};
use crate::scan::schema::serde_util::{double_option, is_false, js_number};
use crate::scan::schema::{ScanDatabase, ScanMeta, ScanPlayer, ScanStaff};
use serde::de::Error as _;
use serde::ser::SerializeStruct;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

pub use crate::scan_scope::ScanScope;

/// One stored scan (an entry of the snapshot index.json).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SnapshotInfo {
    pub id: String,
    /// UTC, ISO 8601.
    pub scanned_at: String,
    pub game_date: Option<String>,
    pub game: String,
    pub game_version: Option<String>,
    pub version_ok: bool,
    pub manager: Option<String>,
    pub my_club: Option<String>,
    pub players: u64,
    pub staff: u64,
    pub database: String,
    /// True for the bundled sample scan (loaded without FM). Serialised only when true.
    #[serde(skip_serializing_if = "is_false")]
    pub sample: bool,
    /// Size of the stored scan on disk.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    /// Players in FM's Player Search result when the scan ran (0 or None: none found).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search_players: Option<u32>,
    /// The same for FM's Staff Search.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search_staff: Option<u32>,
    /// The part of the save the scan holds. None means a whole-save scan.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<ScanScope>,
    /// Your own name for the scan; without one it is called after its in-game date.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Starred: never deleted to make room for new scans (only when you delete it yourself).
    /// Serialised only when true.
    #[serde(skip_serializing_if = "is_false")]
    pub favorite: bool,
}

/// Longest scan name kept.
pub const SNAPSHOT_NAME_MAX: usize = 60;

/// A change to a stored scan: `name` (empty or null clears it) and `favorite`. `name` is None when
/// absent, `Some(None)` for null.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotPatch {
    #[serde(default, skip_serializing_if = "Option::is_none", with = "double_option")]
    pub name: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favorite: Option<bool>,
}

/// A scan name as stored: whitespace runs collapsed to one space, trimmed, at most
/// [`SNAPSHOT_NAME_MAX`] characters. Empty: no name.
pub fn clean_snapshot_name(name: &str) -> String {
    let collapsed = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = collapsed.chars().take(SNAPSHOT_NAME_MAX).collect();
    cut.trim().to_string()
}

/// Only the known fields of a patch sent by the screens: a string or null name, a boolean favorite.
pub fn normalise_snapshot_patch(value: &Value) -> SnapshotPatch {
    let mut out = SnapshotPatch::default();
    if let Some(v) = value.as_object() {
        match v.get("name") {
            Some(Value::Null) => out.name = Some(None),
            Some(Value::String(s)) => out.name = Some(Some(s.clone())),
            _ => {}
        }
        if let Some(Value::Bool(b)) = v.get("favorite") {
            out.favorite = Some(*b);
        }
    }
    out
}

/// What to load from a stored scan. The scan itself keeps its original scope.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SnapshotLoadMode {
    #[default]
    Scouting,
    Club,
}

/// Which part of a scan the screens load. A full FM database (about 400,000 players) is too much
/// for the window, so a big scan loads your club plus the players worth scouting. A scan that fits
/// under the limits is loaded whole. The scan file itself always keeps everyone, and Growth
/// compares them all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadScope {
    /// Players at or above this CA.
    pub min_ca: i32,
    /// Plus young players up to this age...
    pub young_max_age: i32,
    /// ...with at least this PA.
    pub young_min_pa: i32,
    /// At most this many players (best CA first; your club always).
    pub max_players: u32,
    /// Staff at or above this CA.
    pub staff_min_ca: i32,
    pub max_staff: u32,
    /// Load your club's players (including both sides of a loan) and staff only.
    #[serde(default, skip_serializing_if = "is_false")]
    pub only_club: bool,
    /// From a whole-save scan, load only people from FM's search result (plus your club), when the
    /// scan has one. The app does not use it: it loads a whole-save scan by the limits
    /// ([`DEFAULT_LOAD_SCOPE`]). A scan that kept only the search is loaded whole either way.
    pub only_search: bool,
}

/// What the app loads from every scan: your club, plus players with CA 100 or more and young
/// players (21 or under) with PA 130 or more, at most 40,000, best CA first; staff with CA 80 or
/// more, at most 40,000. Fixed, not a setting: 40,000 players load in a few seconds, and the screens
/// stay quick.
pub const DEFAULT_LOAD_SCOPE: LoadScope = LoadScope {
    min_ca: 100,
    young_max_age: 21,
    young_min_pa: 130,
    max_players: 40_000,
    staff_min_ca: 80,
    max_staff: 40_000,
    only_club: false,
    only_search: false,
};

impl Default for LoadScope {
    fn default() -> Self {
        DEFAULT_LOAD_SCOPE
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BySearch {
    pub players: bool,
    pub staff: bool,
}

/// A stored scan as the screens get it: the loaded part, and the totals of the whole scan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedScan {
    pub meta: ScanMeta,
    pub players: Vec<ScanPlayer>,
    pub staff: Vec<ScanStaff>,
    pub total_players: u64,
    pub total_staff: u64,
    /// People in FM's search result in this scan (0: none).
    pub search_players: u64,
    pub search_staff: u64,
    /// Whether only FM's search result (plus your club) was loaded.
    pub by_search: BySearch,
    /// What the scan itself holds.
    pub scope: ScanScope,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrowthQuery {
    /// Only players who gained at least this much CA.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_ca_gain: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_age: Option<i32>,
    /// Player or club name contains.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    pub sort: GrowthSort,
    pub dir: SortDir,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u32>,
    pub limit: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrowthPage {
    /// The requested page of players found in both scans.
    pub rows: Vec<PlayerGrowth>,
    /// Players found in both scans that match the filters.
    pub total: u64,
    /// Players in the later scan with no earlier scan (youth intakes, newly loaded leagues).
    pub new_players: u64,
    /// In-game days between the scans, when both have a date.
    pub days: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopSettings {
    /// Scans to keep, not counting starred ones; older ones are deleted after each new scan.
    pub retention: u32,
    /// F9 starts a search scan from anywhere (also inside FM) while the app runs.
    pub hotkey: bool,
    /// Closing the window hides it and the app stays in the tray, so opening it again is instant
    /// (and F9 keeps working). Quit from the tray icon. Off by default: closing the window quits.
    pub keep_running: bool,
    /// Which half of FM's database to scan.
    pub database: ScanDatabase,
    /// Hide CA, PA and hidden attributes (for players who consider them cheating).
    pub hide_hidden: bool,
    /// Ask GitHub for a newer version when the app starts and every few hours.
    pub check_updates: bool,
    /// Send anonymous page views to the self-hosted Umami (stats.sebastianfoder.com). Nothing from
    /// the save.
    pub usage_stats: bool,
    /// The language picked in the header (a locale code like "fr"), or None to follow Windows. The
    /// app keeps it here because its own pages can't hold cookies: it is sent on to the page server
    /// as the NEXT_LOCALE cookie.
    pub language: Option<String>,
}

pub const DEFAULT_DESKTOP_SETTINGS: DesktopSettings = DesktopSettings {
    retention: 10,
    hotkey: true,
    keep_running: false,
    database: ScanDatabase::Men,
    hide_hidden: false,
    check_updates: true,
    usage_stats: true,
    language: None,
};

impl Default for DesktopSettings {
    fn default() -> Self {
        DEFAULT_DESKTOP_SETTINGS
    }
}

/// JavaScript's `Number(value)` for the JSON values settings can hold; None for NaN.
fn js_to_number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::Bool(b) => Some(*b as u8 as f64),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() { Some(0.0) } else { t.parse::<f64>().ok().filter(|n| n.is_finite()) }
        }
        _ => None,
    }
}

/// A whole number within [min, max], or `fallback`.
fn clamp_int(value: Option<&Value>, min: f64, max: f64, fallback: f64) -> f64 {
    match value {
        None | Some(Value::Null) => fallback,
        Some(Value::String(s)) if s.is_empty() => fallback,
        Some(v) => match js_to_number(v) {
            // Math.round: halves round up.
            Some(n) => (n + 0.5).floor().clamp(min, max),
            None => fallback,
        },
    }
}

/// A language code ("fr", "es-419"): `^[a-z]{2,3}(-[0-9a-z]{2,4})?$`, case-insensitive.
fn is_language_code(s: &str) -> bool {
    let (lang, region) = match s.split_once('-') {
        Some((l, r)) => (l, Some(r)),
        None => (s, None),
    };
    (2..=3).contains(&lang.len())
        && lang.bytes().all(|c| c.is_ascii_alphabetic())
        && region.is_none_or(|r| (2..=4).contains(&r.len()) && r.bytes().all(|c| c.is_ascii_alphanumeric()))
}

/// Clamp and fill settings read from disk or sent by the screens. Old fields (scanMode, load) and
/// unknown ones are dropped.
pub fn normalise_settings(value: &Value) -> DesktopSettings {
    let empty = serde_json::Map::new();
    let v = value.as_object().unwrap_or(&empty);
    let d = &DEFAULT_DESKTOP_SETTINGS;
    let bool_or = |k: &str, fallback: bool| v.get(k).and_then(Value::as_bool).unwrap_or(fallback);
    DesktopSettings {
        retention: clamp_int(v.get("retention"), 1.0, 500.0, d.retention as f64) as u32,
        hotkey: bool_or("hotkey", d.hotkey),
        keep_running: bool_or("keepRunning", d.keep_running),
        database: match v.get("database").and_then(Value::as_str) {
            Some("women") => ScanDatabase::Women,
            Some("both") => ScanDatabase::Both,
            _ => ScanDatabase::Men,
        },
        hide_hidden: v.get("hideHidden") == Some(&Value::Bool(true)),
        check_updates: v.get("checkUpdates") != Some(&Value::Bool(false)),
        usage_stats: v.get("usageStats") != Some(&Value::Bool(false)),
        // The page server ignores a language it does not have.
        language: v.get("language").and_then(Value::as_str).filter(|s| is_language_code(s)).map(str::to_string),
    }
}

/// `settings` with the fields of `patch` (an object from the screens) applied, normalised.
pub fn patch_settings(settings: &DesktopSettings, patch: &Value) -> DesktopSettings {
    let mut merged = match serde_json::to_value(settings) {
        Ok(Value::Object(m)) => m,
        _ => serde_json::Map::new(),
    };
    if let Some(p) = patch.as_object() {
        for (k, v) in p {
            merged.insert(k.clone(), v.clone());
        }
    }
    normalise_settings(&Value::Object(merged))
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ScanProgress {
    pub phase: String,
    /// 0..1
    #[serde(serialize_with = "js_number")]
    pub progress: f64,
}

/// The result of a scan. Serialised with an `ok` boolean like the TypeScript union.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
pub enum ScanOutcome {
    Ok {
        snapshot: SnapshotInfo,
        log: Vec<String>,
    },
    Failed {
        /// The reader's error code: not-running, no-access, not-loaded, nothing-found,
        /// too-much-unread, no-search, no-club, busy, failed, missing-reader.
        code: String,
        message: String,
        log: Vec<String>,
    },
}

impl Serialize for ScanOutcome {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            ScanOutcome::Ok { snapshot, log } => {
                let mut st = s.serialize_struct("ScanOutcome", 3)?;
                st.serialize_field("ok", &true)?;
                st.serialize_field("snapshot", snapshot)?;
                st.serialize_field("log", log)?;
                st.end()
            }
            ScanOutcome::Failed { code, message, log } => {
                let mut st = s.serialize_struct("ScanOutcome", 4)?;
                st.serialize_field("ok", &false)?;
                st.serialize_field("code", code)?;
                st.serialize_field("message", message)?;
                st.serialize_field("log", log)?;
                st.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for ScanOutcome {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Raw {
            ok: bool,
            snapshot: Option<SnapshotInfo>,
            #[serde(default)]
            log: Vec<String>,
            code: Option<String>,
            message: Option<String>,
        }
        let r = Raw::deserialize(d)?;
        if r.ok {
            let snapshot = r.snapshot.ok_or_else(|| D::Error::missing_field("snapshot"))?;
            Ok(ScanOutcome::Ok { snapshot, log: r.log })
        } else {
            Ok(ScanOutcome::Failed { code: r.code.unwrap_or_default(), message: r.message.unwrap_or_default(), log: r.log })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstallPhase {
    Downloading,
    Verifying,
    Starting,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct InstallProgress {
    pub phase: InstallPhase,
    #[serde(serialize_with = "js_number")]
    pub progress: f64,
}

/// What the app knows about updates.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateState {
    /// The running version.
    pub current: String,
    /// The newest desktop release found, when a check succeeded.
    pub latest: Option<DesktopRelease>,
    /// `latest` is newer than `current`.
    pub available: bool,
    /// When the last check finished (ISO), None before the first.
    pub checked_at: Option<String>,
    pub checking: bool,
    /// Why the last check or update failed.
    pub error: Option<String>,
    /// Installing an update: downloading (0..1), then starting the installer (the app then closes).
    pub install: Option<InstallProgress>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn snapshot_names_and_patches() {
        assert_eq!(clean_snapshot_name(" a \n b "), "a b");
        assert_eq!(clean_snapshot_name("  Before the   January window  "), "Before the January window");
        assert_eq!(clean_snapshot_name(&"x".repeat(200)).len(), SNAPSHOT_NAME_MAX);
        assert_eq!(clean_snapshot_name("   "), "");
        assert_eq!(
            normalise_snapshot_patch(&json!({ "name": "A", "favorite": true, "id": "x", "players": 9 })),
            SnapshotPatch { name: Some(Some("A".into())), favorite: Some(true) }
        );
        assert_eq!(normalise_snapshot_patch(&json!({ "name": 5, "favorite": "yes" })), SnapshotPatch::default());
        assert_eq!(normalise_snapshot_patch(&Value::Null), SnapshotPatch::default());
        let null_name = normalise_snapshot_patch(&json!({ "name": null }));
        assert_eq!(null_name.name, Some(None));
        assert_eq!(serde_json::to_value(&null_name).unwrap(), json!({ "name": null }));
        assert_eq!(serde_json::from_value::<SnapshotPatch>(json!({ "name": null })).unwrap(), null_name);
        assert_eq!(serde_json::from_value::<SnapshotPatch>(json!({})).unwrap(), SnapshotPatch::default());
    }

    #[test]
    fn settings_from_older_versions_drop_the_scan_mode_and_load_limits() {
        let old = normalise_settings(&json!({ "hideHidden": true, "retention": 3, "scanMode": "full", "load": { "minCa": 70 } }));
        let v = serde_json::to_value(&old).unwrap();
        assert!(v.get("scanMode").is_none() && v.get("load").is_none());
        assert!(old.hide_hidden);
        assert_eq!(old.retention, 3);
        assert_eq!(normalise_settings(&Value::Null), DEFAULT_DESKTOP_SETTINGS);
    }

    #[test]
    fn settings_are_clamped_and_checked() {
        let s = normalise_settings(&json!({
            "retention": 9999, "hotkey": "yes", "database": "women", "checkUpdates": 0, "usageStats": false, "language": "es-419"
        }));
        assert_eq!(s.retention, 500);
        assert!(s.hotkey);
        assert_eq!(s.database, ScanDatabase::Women);
        assert!(s.check_updates);
        assert!(!s.usage_stats);
        assert_eq!(s.language.as_deref(), Some("es-419"));
        assert_eq!(normalise_settings(&json!({ "retention": "4.5" })).retention, 5);
        assert_eq!(normalise_settings(&json!({ "retention": 0 })).retention, 1);
        assert_eq!(normalise_settings(&json!({ "retention": "" })).retention, 10);
        assert_eq!(normalise_settings(&json!({ "retention": "abc" })).retention, 10);
        assert_eq!(normalise_settings(&json!({ "language": "../x" })).language, None);
        assert_eq!(normalise_settings(&json!({ "language": "english" })).language, None);
        let patched = patch_settings(&DEFAULT_DESKTOP_SETTINGS, &json!({ "hideHidden": true, "bogus": 1 }));
        assert!(patched.hide_hidden);
        assert_eq!(patched.retention, 10);
        // The JSON written to settings.json, in the TypeScript key order.
        assert_eq!(
            serde_json::to_string(&DEFAULT_DESKTOP_SETTINGS).unwrap(),
            r#"{"retention":10,"hotkey":true,"keepRunning":false,"database":"men","hideHidden":false,"checkUpdates":true,"usageStats":true,"language":null}"#
        );
    }

    #[test]
    fn scan_outcome_json() {
        let failed = ScanOutcome::Failed { code: "busy".into(), message: "m".into(), log: vec!["a".into()] };
        let v = serde_json::to_value(&failed).unwrap();
        assert_eq!(v, json!({ "ok": false, "code": "busy", "message": "m", "log": ["a"] }));
        assert_eq!(serde_json::from_value::<ScanOutcome>(v).unwrap(), failed);
        let ok = ScanOutcome::Ok { snapshot: SnapshotInfo { id: "x".into(), ..Default::default() }, log: vec![] };
        let v = serde_json::to_value(&ok).unwrap();
        assert_eq!(v["ok"], json!(true));
        assert!(v["snapshot"].get("favorite").is_none());
        assert_eq!(serde_json::from_value::<ScanOutcome>(v).unwrap(), ok);
        assert_eq!(serde_json::to_string(&ScanProgress { phase: "p".into(), progress: 1.0 }).unwrap(), r#"{"phase":"p","progress":1}"#);
    }

    #[test]
    fn load_scope_json() {
        let v = serde_json::to_value(DEFAULT_LOAD_SCOPE).unwrap();
        assert_eq!(
            v,
            json!({ "minCa": 100, "youngMaxAge": 21, "youngMinPa": 130, "maxPlayers": 40000, "staffMinCa": 80, "maxStaff": 40000, "onlySearch": false })
        );
        let q: GrowthQuery = serde_json::from_value(json!({ "sort": "attributeChange", "dir": "asc", "limit": 5 })).unwrap();
        assert_eq!(q.sort, GrowthSort::AttributeChange);
        assert_eq!(q.dir, SortDir::Asc);
    }
}
