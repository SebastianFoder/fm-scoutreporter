//! Columns only the Squad views export (port of squad/squad-fields.ts; see the FM View Exporter column
//! reference, github.com/ElectroHugin/FM-View-Exporter, docs/columns/fm27.csv). The player parser
//! ignores them; Squad analysis reads them per player by Unique ID.

use crate::parser::csv_utils::{csv_lines, detect_delimiter, split_csv_line_into};
use crate::parser::export_locale::english_export;
use crate::util::js_trim;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SquadFields {
    /// FM team sheet: the position the player is picked at ("D (C)"), "S1"... for the bench, or None.
    pub picked: Option<String>,
    /// Info flags ("Inj", "Wnt"...). Only "Inj" is used: the other codes are not documented.
    pub info: Option<String>,
    /// Agreed playing time (squad status): "Star Player", "Important Player", "Out On Loan"...
    pub playing_time: Option<String>,
    /// Current injury, or None when fit.
    pub injury: Option<String>,
    /// Time missed through injury, in days.
    pub time_missed_days: Option<f64>,
    pub happiness: Option<String>,
    pub personality: Option<String>,
    /// Coach report stars, 0-5, relative to your own squad. Not CA/PA.
    pub ability_stars: Option<f64>,
    pub potential_stars: Option<f64>,
}

/// Which squad-only columns the export had, so the page only offers what it can use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SquadColumns {
    pub picked: bool,
    pub playing_time: bool,
    pub injury: bool,
    pub time_missed: bool,
    pub happiness: bool,
    pub personality: bool,
    pub stars: bool,
}

impl SquadColumns {
    pub fn any(&self) -> bool {
        self.picked
            || self.playing_time
            || self.injury
            || self.time_missed
            || self.happiness
            || self.personality
            || self.stars
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParsedSquadFields {
    /// By Unique ID, in file order.
    pub by_id: IndexMap<String, SquadFields>,
    pub columns: SquadColumns,
}

fn norm(h: &str) -> String {
    h.chars().flat_map(char::to_lowercase).filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect()
}

/// "-", "" and "N/A" mean nothing.
fn text(v: Option<&str>) -> Option<String> {
    let t = js_trim(v.unwrap_or(""));
    if t.is_empty() || t == "-" || t.to_uppercase() == "N/A" { None } else { Some(t.to_string()) }
}

/// `^\d+(\.\d+)?$`.
fn is_decimal(t: &str) -> bool {
    let (int, frac) = match t.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (t, None),
    };
    !int.is_empty()
        && int.bytes().all(|b| b.is_ascii_digit())
        && frac.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
}

fn stars(v: Option<&str>) -> Option<f64> {
    let t = js_trim(v.unwrap_or(""));
    if !is_decimal(t) {
        return None;
    }
    let n: f64 = t.parse().ok()?;
    if (0.0..=5.0).contains(&n) { Some(n) } else { None }
}

/// "9 days", "3 weeks", "2 months" in days; None when unreadable.
pub fn parse_time_missed(v: Option<&str>) -> Option<f64> {
    let t = js_trim(v?);
    let digits = t.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let n: f64 = t[..digits].parse().ok()?;
    let unit = t[digits..].trim_start_matches(char::is_whitespace).to_ascii_lowercase();
    let unit = unit.strip_suffix('s').unwrap_or(&unit);
    let days = match unit {
        "day" => 1.0,
        "week" => 7.0,
        "month" => 30.0,
        "year" => 365.0,
        _ => return None,
    };
    Some(n * days)
}

pub fn parse_squad_fields(csv: &str) -> ParsedSquadFields {
    // An export from FM in another language reads as the English one.
    let english = english_export(csv);
    let lines: Vec<&str> = csv_lines(&english).collect();
    let mut by_id: IndexMap<String, SquadFields> = IndexMap::new();
    if lines.len() <= 1 {
        return ParsedSquadFields { by_id, columns: SquadColumns::default() };
    }

    let delimiter = detect_delimiter(lines[0]);
    let mut cells: Vec<Cow<str>> = Vec::new();
    split_csv_line_into(lines[0], delimiter, &mut cells);
    let mut index: HashMap<String, usize> = HashMap::new();
    for (i, h) in cells.iter().enumerate() {
        index.entry(norm(h)).or_insert(i);
    }
    // "Ability" / "Potential" are the coach's star ratings; the hidden values are "CA" / "PA".
    let has = |h: &str| index.contains_key(h);
    let columns = SquadColumns {
        picked: has("picked"),
        playing_time: has("playingtime"),
        injury: has("injury") || has("inf"),
        time_missed: has("timemissed"),
        happiness: has("happiness"),
        personality: has("personality"),
        stars: has("ability") && has("potential"),
    };
    let Some(id_col) = index.get("uniqueid").or_else(|| index.get("uid")).copied() else {
        return ParsedSquadFields { by_id, columns: SquadColumns::default() };
    };
    let col = |h: &str| index.get(h).copied();
    let (c_picked, c_inf, c_time, c_injury, c_missed, c_happy, c_pers, c_ability, c_potential) = (
        col("picked"),
        col("inf"),
        col("playingtime"),
        col("injury"),
        col("timemissed"),
        col("happiness"),
        col("personality"),
        col("ability"),
        col("potential"),
    );

    for line in &lines[1..] {
        split_csv_line_into(line, delimiter, &mut cells);
        let get = |i: Option<usize>| -> Option<&str> { i.and_then(|i| cells.get(i)).map(|c| c.as_ref()) };
        let Some(id) = cells.get(id_col).map(|c| js_trim(c)).filter(|s| !s.is_empty()) else { continue };
        let fields = SquadFields {
            picked: text(get(c_picked)),
            info: text(get(c_inf)),
            playing_time: text(get(c_time)),
            injury: text(get(c_injury)),
            time_missed_days: parse_time_missed(text(get(c_missed)).as_deref()),
            happiness: text(get(c_happy)),
            personality: text(get(c_pers)),
            ability_stars: if columns.stars { stars(get(c_ability)) } else { None },
            potential_stars: if columns.stars { stars(get(c_potential)) } else { None },
        };
        by_id.insert(id.to_string(), fields);
    }
    ParsedSquadFields { by_id, columns }
}

/// Out on loan at another club: not available to pick.
pub fn is_on_loan(f: Option<&SquadFields>) -> bool {
    f.and_then(|f| f.playing_time.as_deref()).is_some_and(|t| t.to_lowercase() == "out on loan")
}

/// `\b<word>\b`, case-insensitive (ASCII word characters).
fn has_word(s: &str, word: &str) -> bool {
    let b = s.as_bytes();
    let w = word.len();
    let is_word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    (0..=b.len().saturating_sub(w)).any(|i| {
        b.len() >= w
            && b[i..i + w].eq_ignore_ascii_case(word.as_bytes())
            && (i == 0 || !is_word(b[i - 1]))
            && (i + w == b.len() || !is_word(b[i + w]))
    })
}

/// Injured now (the Injury column, or the "Inj" info flag).
pub fn is_injured(f: Option<&SquadFields>) -> bool {
    f.is_some_and(|f| {
        f.injury.as_deref().is_some_and(|s| !s.is_empty()) || has_word(f.info.as_deref().unwrap_or(""), "inj")
    })
}

/// A bench spot: "S1", "S2"... ("S" alone from an export whose bench spots have no number).
pub fn is_bench_spot(picked: &str) -> bool {
    let b = picked.as_bytes();
    !b.is_empty() && b[0].eq_ignore_ascii_case(&b'S') && b[1..].iter().all(u8::is_ascii_digit)
}

/// In FM's starting eleven: picked at a position rather than on the bench (S1, S2...).
pub fn is_picked_to_start(f: Option<&SquadFields>) -> bool {
    f.and_then(|f| f.picked.as_deref()).is_some_and(|p| !p.is_empty() && !is_bench_spot(p))
}

/// Squad statuses that promise a regular starting place.
const STARTER_STATUSES: [&str; 4] = ["star player", "important player", "regular starter", "first-choice goalkeeper"];
/// Squad statuses that promise little football, though no development minutes either.
const BACKUP_STATUSES: [&str; 6] =
    ["squad player", "impact sub", "fringe player", "not needed", "cup goalkeeper", "domestic cup goalkeeper"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StatusTier {
    Starter,
    Backup,
    Prospect,
    Other,
}

pub fn status_tier(playing_time: Option<&str>) -> StatusTier {
    let s = playing_time.unwrap_or("").to_lowercase();
    if STARTER_STATUSES.contains(&s.as_str()) {
        StatusTier::Starter
    } else if BACKUP_STATUSES.contains(&s.as_str()) {
        StatusTier::Backup
    } else if s.contains("prospect") || s.contains("youngster") {
        StatusTier::Prospect
    } else {
        StatusTier::Other
    }
}
