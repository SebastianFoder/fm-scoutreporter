//! Growth between two scans of the same save (port of scan/growth.ts): how much each player's CA,
//! PA and attributes changed since an earlier scan. Players only in the newer scan (youth intake,
//! newly loaded leagues) have no baseline and are counted separately.

use crate::attributes::AttributeKey;
use crate::scan::schema::{ScanFile, ScanPlayer};
use crate::text::compare_names;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributeChange {
    pub key: AttributeKey,
    pub from: u8,
    pub to: u8,
}

impl AttributeChange {
    pub fn delta(&self) -> i32 {
        self.to as i32 - self.from as i32
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerGrowth {
    pub player: ScanPlayer,
    pub ca_from: i32,
    pub ca_change: i32,
    pub pa_change: i32,
    /// Sum of all visible attribute changes.
    pub attribute_change: i32,
    /// Attributes that changed, biggest change first.
    pub changes: Vec<AttributeChange>,
    pub age_from: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrowthReport {
    pub rows: Vec<PlayerGrowth>,
    /// Players in the newer scan without a baseline in the older one.
    pub new_players: Vec<ScanPlayer>,
    /// In-game days between the scans, when both have a date.
    pub days: Option<i64>,
}

/// Days from 1970-01-01 to a civil date (proleptic Gregorian).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Milliseconds since the epoch of an ISO date ("2027-08-14") or UTC date-time
/// ("2026-11-12T18:00:00Z", fractions allowed), like `Date.parse` for these forms.
pub fn parse_iso_ms(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let num = |r: std::ops::Range<usize>| -> Option<i64> {
        let part = s.get(r)?;
        if part.is_empty() || !part.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        part.parse().ok()
    };
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let mut ms = days_from_civil(y, m, d) * 86_400_000;
    if b.len() > 10 {
        if b[10] != b'T' || b.len() < 16 || b[13] != b':' {
            return None;
        }
        let (hh, mm) = (num(11..13)?, num(14..16)?);
        let mut i = 16;
        let mut ss = 0;
        let mut frac = 0;
        if b.get(i) == Some(&b':') {
            ss = num(17..19)?;
            i = 19;
            if b.get(i) == Some(&b'.') {
                let start = i + 1;
                let mut end = start;
                while end < b.len() && b[end].is_ascii_digit() {
                    end += 1;
                }
                let digits = s.get(start..end.min(start + 3))?;
                frac = format!("{digits:0<3}").parse::<i64>().ok()?;
                i = end;
            }
        }
        match &s[i..] {
            "Z" | "" | "+00:00" => {}
            _ => return None,
        }
        ms += ((hh * 60 + mm) * 60 + ss) * 1000 + frac;
    }
    Some(ms)
}

pub fn days_between(a: Option<&str>, b: Option<&str>) -> Option<i64> {
    let (a, b) = (a.filter(|s| !s.is_empty())?, b.filter(|s| !s.is_empty())?);
    let ms = parse_iso_ms(b)? - parse_iso_ms(a)?;
    Some((ms as f64 / 86_400_000.0).round() as i64)
}

/// Compare like JavaScript's `localeCompare` does for ASCII keys: case-insensitive first.
fn locale_cmp(a: &str, b: &str) -> Ordering {
    let lower = |s: &str| s.to_lowercase();
    lower(a).cmp(&lower(b)).then_with(|| b.cmp(a))
}

/// How one player changed from `prev` (the older scan) to `p`.
pub fn player_growth(prev: &ScanPlayer, p: &ScanPlayer) -> PlayerGrowth {
    let mut changes = Vec::new();
    let mut attribute_change = 0;
    for k in AttributeKey::ALL {
        let (Some(to), Some(from)) = (p.attributes.get(k), prev.attributes.get(k)) else { continue };
        if from == to {
            continue;
        }
        let c = AttributeChange { key: k, from, to };
        attribute_change += c.delta();
        changes.push(c);
    }
    changes.sort_by(|a, b| b.delta().abs().cmp(&a.delta().abs()).then_with(|| locale_cmp(a.key.as_str(), b.key.as_str())));
    PlayerGrowth {
        player: p.clone(),
        ca_from: prev.ca as i32,
        ca_change: p.ca as i32 - prev.ca as i32,
        pa_change: p.pa as i32 - prev.pa as i32,
        attribute_change,
        changes,
        age_from: prev.age,
    }
}

pub fn compare_scans(older: &ScanFile, newer: &ScanFile) -> GrowthReport {
    let before: HashMap<i64, &ScanPlayer> = older.players.iter().map(|p| (p.uid, p)).collect();
    let mut rows = Vec::new();
    let mut new_players = Vec::new();
    for p in &newer.players {
        match before.get(&p.uid) {
            Some(prev) => rows.push(player_growth(prev, p)),
            None => new_players.push(p.clone()),
        }
    }
    GrowthReport { rows, new_players, days: days_between(older.meta.game_date.as_deref(), newer.meta.game_date.as_deref()) }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GrowthSort {
    #[default]
    CaChange,
    AttributeChange,
    PaChange,
    Ca,
    Age,
    Name,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortDir {
    Asc,
    #[default]
    Desc,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrowthFilter {
    /// Only players who gained at least this much CA.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_ca_gain: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_age: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
}

pub fn filter_growth<'a>(rows: &'a [PlayerGrowth], f: &GrowthFilter) -> Vec<&'a PlayerGrowth> {
    let q = f.query.as_deref().map(|q| q.trim().to_lowercase()).filter(|q| !q.is_empty());
    rows.iter()
        .filter(|r| {
            f.min_ca_gain.is_none_or(|m| r.ca_change >= m)
                && f.max_age.is_none_or(|m| r.player.age.unwrap_or(0) as i32 <= m)
                && q.as_deref().is_none_or(|q| {
                    r.player.name.to_lowercase().contains(q) || r.player.club.as_deref().unwrap_or("").to_lowercase().contains(q)
                })
        })
        .collect()
}

pub fn sort_growth<'a>(rows: &[&'a PlayerGrowth], sort: GrowthSort, dir: SortDir) -> Vec<&'a PlayerGrowth> {
    let mut out = rows.to_vec();
    let cmp = |a: &PlayerGrowth, b: &PlayerGrowth| -> Ordering {
        let num = |r: &PlayerGrowth| -> i32 {
            match sort {
                GrowthSort::CaChange => r.ca_change,
                GrowthSort::AttributeChange => r.attribute_change,
                GrowthSort::PaChange => r.pa_change,
                GrowthSort::Ca => r.player.ca as i32,
                GrowthSort::Age => r.player.age.unwrap_or(0) as i32,
                GrowthSort::Name => 0,
            }
        };
        let c = if sort == GrowthSort::Name {
            // `localeCompare`: ICU order ("André" before "Andreas"), accents and case breaking ties.
            let (an, bn) = (a.player.name.to_lowercase(), b.player.name.to_lowercase());
            compare_names(&an, &bn).then_with(|| locale_cmp(&an, &bn))
        } else {
            num(a).cmp(&num(b))
        };
        let c = if dir == SortDir::Asc { c } else { c.reverse() };
        c.then_with(|| b.ca_change.cmp(&a.ca_change))
    };
    out.sort_by(|a, b| cmp(a, b));
    out
}
