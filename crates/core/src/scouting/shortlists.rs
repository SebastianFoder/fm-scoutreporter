//! Named shortlists and saved views, kept in this browser (or the desktop app) only (port of
//! scouting/shortlists.ts).
//!
//! A shortlist belongs to one dataset scope (a career, the sample, ...; see dataset.rs): FM player IDs
//! repeat across saves, so an entry is only matched to players of the same scope. Each entry keeps a
//! copy of what it last saw, so a player missing from new data still shows who they were.
//!
//! The TypeScript functions returned a new store; these change the store in place. Those that may
//! leave it unchanged return whether they changed it, so callers can skip a write.

use crate::player::PlayerAttributes;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryStatus {
    #[default]
    Watching,
    Compare,
    Passed,
}

pub const ENTRY_STATUSES: [EntryStatus; 3] = [EntryStatus::Watching, EntryStatus::Compare, EntryStatus::Passed];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntrySnapshot {
    pub name: String,
    pub position: String,
    #[serde(serialize_with = "crate::weights::ser_js_number")]
    pub age: f64,
    pub fee: Option<String>,
    pub wage: Option<String>,
    /// Confirmed free agent (scans only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_agent: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortlistEntry {
    /// FM Unique ID, within the list's scope.
    pub id: String,
    pub added_at: String,
    pub status: EntryStatus,
    pub note: String,
    pub snapshot: EntrySnapshot,
    /// When the player was last in the loaded data (the data's own time where known).
    pub last_seen_at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shortlist {
    pub id: String,
    pub name: String,
    pub scope: String,
    /// The scope's name when the list was made, to tell lists of other careers apart.
    pub scope_label: String,
    pub created_at: String,
    pub entries: Vec<ShortlistEntry>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedView {
    pub id: String,
    pub name: String,
    /// The Players URL query it restores (criteria, sort, search, scoring profile).
    pub query: String,
    pub created_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScoutingStore {
    pub version: u32,
    pub shortlists: Vec<Shortlist>,
    pub views: Vec<SavedView>,
    /// The list the Players screen adds to, per scope.
    pub active: IndexMap<String, String>,
}

impl Default for ScoutingStore {
    fn default() -> Self {
        ScoutingStore { version: 1, shortlists: Vec::new(), views: Vec::new(), active: IndexMap::new() }
    }
}

/// An empty store (`EMPTY_STORE`).
pub fn empty_store() -> ScoutingStore {
    ScoutingStore::default()
}

fn str_or(v: Option<&Value>, fallback: &str) -> String {
    v.and_then(Value::as_str).unwrap_or(fallback).to_string()
}

fn parse_entry(v: &Value) -> Option<ShortlistEntry> {
    let obj = v.as_object()?;
    let id = obj.get("id")?.as_str().filter(|s| !s.is_empty())?;
    let empty = serde_json::Map::new();
    let s = obj.get("snapshot").and_then(Value::as_object).unwrap_or(&empty);
    let status = match obj.get("status").and_then(Value::as_str) {
        Some("compare") => EntryStatus::Compare,
        Some("passed") => EntryStatus::Passed,
        _ => EntryStatus::Watching,
    };
    Some(ShortlistEntry {
        id: id.to_string(),
        added_at: str_or(obj.get("addedAt"), ""),
        status,
        note: str_or(obj.get("note"), ""),
        snapshot: EntrySnapshot {
            name: str_or(s.get("name"), id),
            position: str_or(s.get("position"), ""),
            age: s.get("age").and_then(Value::as_f64).unwrap_or(0.0),
            fee: s.get("fee").and_then(Value::as_str).map(str::to_string),
            wage: s.get("wage").and_then(Value::as_str).map(str::to_string),
            free_agent: if s.get("freeAgent") == Some(&Value::Bool(true)) { Some(true) } else { None },
        },
        last_seen_at: str_or(obj.get("lastSeenAt"), ""),
    })
}

/// A stored value as a store; anything unreadable is dropped rather than failing the page.
pub fn parse_store(raw: &Value) -> ScoutingStore {
    let Some(obj) = raw.as_object() else { return empty_store() };
    if obj.get("version").and_then(Value::as_f64) != Some(1.0) {
        return empty_store();
    }
    let arr = |k: &str| obj.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    let shortlists = arr("shortlists")
        .iter()
        .filter_map(|l| {
            let l = l.as_object()?;
            let id = l.get("id")?.as_str()?;
            let scope = l.get("scope")?.as_str()?;
            let mut seen: Vec<String> = Vec::new();
            let entries = l
                .get("entries")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[])
                .iter()
                .filter_map(parse_entry)
                .filter(|e| {
                    if seen.contains(&e.id) {
                        return false;
                    }
                    seen.push(e.id.clone());
                    true
                })
                .collect();
            Some(Shortlist {
                id: id.to_string(),
                name: str_or(l.get("name"), "Shortlist"),
                scope: scope.to_string(),
                scope_label: str_or(l.get("scopeLabel"), ""),
                created_at: str_or(l.get("createdAt"), ""),
                entries,
            })
        })
        .collect();
    let views = arr("views")
        .iter()
        .filter_map(|v| {
            let v = v.as_object()?;
            let id = v.get("id")?.as_str()?;
            let query = v.get("query")?.as_str()?;
            Some(SavedView {
                id: id.to_string(),
                name: str_or(v.get("name"), "View"),
                query: query.to_string(),
                created_at: str_or(v.get("createdAt"), ""),
            })
        })
        .collect();
    let mut active = IndexMap::new();
    if let Some(a) = obj.get("active").and_then(Value::as_object) {
        for (k, v) in a {
            if let Some(v) = v.as_str() {
                active.insert(k.clone(), v.to_string());
            }
        }
    }
    ScoutingStore { version: 1, shortlists, views, active }
}

pub fn snapshot_of(p: &PlayerAttributes) -> EntrySnapshot {
    EntrySnapshot {
        name: p.player.clone(),
        position: p.position.clone(),
        age: p.age as f64,
        fee: p.transfer_value_range.clone(),
        wage: p.wage.clone(),
        free_agent: if p.free_agent == Some(true) { Some(true) } else { None },
    }
}

fn to_base36(mut n: u64) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".into();
    }
    let mut out = Vec::new();
    while n > 0 {
        out.push(DIGITS[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// A new id: `<prefix>_<time base 36><counter base 36><4 random base-36 characters>`.
pub fn new_id(prefix: &str) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    static SEED: AtomicU64 = AtomicU64::new(0x9e37_79b9_7f4a_7c15);
    let counter = (COUNTER.fetch_add(1, Ordering::Relaxed) + 1) % 1_000_000;
    let now =
        web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    // xorshift, seeded from the time and the counter: ids only need to differ, not be unpredictable.
    let mut x = SEED.load(Ordering::Relaxed) ^ now.rotate_left(17) ^ counter.wrapping_mul(0x2545_f491_4f6c_dd1d);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    SEED.store(x, Ordering::Relaxed);
    let random: String =
        (0..4).map(|i| b"0123456789abcdefghijklmnopqrstuvwxyz"[((x >> (i * 8)) % 36) as usize] as char).collect();
    format!("{prefix}_{}{}{random}", to_base36(now), to_base36(counter))
}

impl ScoutingStore {
    fn list_mut(&mut self, id: &str) -> Option<&mut Shortlist> {
        self.shortlists.iter_mut().find(|l| l.id == id)
    }

    /// Create a list in `scope` and make it the scope's active list.
    pub fn create_shortlist(&mut self, name: &str, scope: &str, scope_label: &str, now: &str) -> Shortlist {
        let trimmed = name.trim();
        let list = Shortlist {
            id: new_id("sl"),
            name: if trimmed.is_empty() { "Shortlist".into() } else { trimmed.into() },
            scope: scope.into(),
            scope_label: scope_label.into(),
            created_at: now.into(),
            entries: Vec::new(),
        };
        self.shortlists.push(list.clone());
        self.active.insert(scope.into(), list.id.clone());
        list
    }

    pub fn rename_shortlist(&mut self, id: &str, name: &str) {
        if let Some(l) = self.list_mut(id) {
            let t = name.trim();
            if !t.is_empty() {
                l.name = t.into();
            }
        }
    }

    pub fn delete_shortlist(&mut self, id: &str) {
        self.shortlists.retain(|l| l.id != id);
    }

    /// Add a player; a player already on the list keeps their note and status.
    pub fn add_to_shortlist(&mut self, list_id: &str, p: &PlayerAttributes, seen_at: &str, now: &str) {
        if let Some(l) = self.list_mut(list_id) {
            if l.entries.iter().any(|e| e.id == p.unique_id) {
                return;
            }
            l.entries.push(ShortlistEntry {
                id: p.unique_id.clone(),
                added_at: now.into(),
                status: EntryStatus::Watching,
                note: String::new(),
                snapshot: snapshot_of(p),
                last_seen_at: seen_at.into(),
            });
        }
    }

    pub fn remove_from_shortlist(&mut self, list_id: &str, player_id: &str) {
        if let Some(l) = self.list_mut(list_id) {
            l.entries.retain(|e| e.id != player_id);
        }
    }

    /// Change an entry's status and/or note.
    pub fn update_entry(&mut self, list_id: &str, player_id: &str, status: Option<EntryStatus>, note: Option<&str>) {
        if let Some(l) = self.list_mut(list_id) {
            for e in l.entries.iter_mut().filter(|e| e.id == player_id) {
                if let Some(s) = status {
                    e.status = s;
                }
                if let Some(n) = note {
                    e.note = n.into();
                }
            }
        }
    }

    /// Refresh the entries of `scope`'s lists from the loaded players: a fresh snapshot and last-seen
    /// time for everyone present. Players not in the data keep what they had. Returns false when
    /// nothing changed, so callers can skip a write.
    pub fn refresh_seen<'a>(
        &mut self,
        scope: &str,
        lookup: impl Fn(&str) -> Option<&'a PlayerAttributes>,
        seen_at: &str,
    ) -> bool {
        let mut changed = false;
        for l in self.shortlists.iter_mut().filter(|l| l.scope == scope) {
            for e in &mut l.entries {
                let Some(p) = lookup(&e.id) else { continue };
                let snapshot = snapshot_of(p);
                if e.last_seen_at == seen_at && snapshot == e.snapshot {
                    continue;
                }
                e.snapshot = snapshot;
                e.last_seen_at = seen_at.into();
                changed = true;
            }
        }
        changed
    }

    /// Save a view; a view with the same name (ignoring case) gets the new query instead.
    pub fn save_view(&mut self, name: &str, query: &str, now: &str) -> SavedView {
        let t = name.trim();
        let clean = if t.is_empty() { "View" } else { t };
        if let Some(existing) = self.views.iter_mut().find(|v| v.name.to_lowercase() == clean.to_lowercase()) {
            existing.query = query.into();
            return existing.clone();
        }
        let view = SavedView { id: new_id("view"), name: clean.into(), query: query.into(), created_at: now.into() };
        self.views.push(view.clone());
        view
    }

    pub fn delete_view(&mut self, id: &str) {
        self.views.retain(|v| v.id != id);
    }

    /// Make `id` the scope's active list. Returns false when it already was.
    pub fn set_active_shortlist(&mut self, scope: &str, id: &str) -> bool {
        if self.active.get(scope).map(String::as_str) == Some(id) {
            return false;
        }
        self.active.insert(scope.into(), id.into());
        true
    }

    /// The list to add to in `scope`: the chosen one, else the first of the scope.
    pub fn active_shortlist(&self, scope: &str) -> Option<&Shortlist> {
        let chosen = self.active.get(scope);
        self.shortlists
            .iter()
            .filter(|l| l.scope == scope)
            .find(|l| Some(&l.id) == chosen)
            .or_else(|| self.shortlists.iter().find(|l| l.scope == scope))
    }
}

/// A list entry with the loaded player for it.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedEntry<'a, P> {
    pub entry: &'a ShortlistEntry,
    /// None when the player is not in the data (or the list is another scope's).
    pub player: Option<P>,
}

/// A list's entries with the loaded player for each.
pub fn resolve_entries<'a, P>(
    list: &'a Shortlist,
    scope: &str,
    lookup: impl Fn(&str) -> Option<P>,
) -> Vec<ResolvedEntry<'a, P>> {
    let same = list.scope == scope;
    list.entries.iter().map(|e| ResolvedEntry { entry: e, player: if same { lookup(&e.id) } else { None } }).collect()
}
