//! Staff view CSV exports (port of staff/staff-parser.ts).

use crate::parser::csv_utils::{csv_lines, detect_delimiter, split_csv_line_into};
use crate::parser::export_locale::english_export;
use crate::staff::staff_attributes::{STAFF_ATTRIBUTES, StaffAttributeKey, StaffAttributes, parse_staff_rating};
use crate::util::{js_number, js_trim};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffMember {
    pub unique_id: String,
    pub name: String,
    /// FM's status column (FrA = free agent, Wnt = wanted, ...); empty when none.
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub preferred_job: String,
    /// Empty for free agents.
    #[serde(default)]
    pub club: String,
    #[serde(default)]
    pub personality: String,
    #[serde(default)]
    pub eu_national: bool,
    #[serde(default)]
    pub age: Option<u16>,
    #[serde(default)]
    pub nationality: String,
    /// None when the export left the attribute out or hid it.
    #[serde(default)]
    pub attributes: StaffAttributes,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StaffParseResult {
    pub staff: Vec<StaffMember>,
    /// Attributes the header named.
    pub columns: Vec<StaffAttributeKey>,
    /// False when the header has (almost) no staff-only columns, e.g. a player export.
    pub is_staff_export: bool,
    /// Rows dropped because the same person (by UID) was already imported.
    pub duplicates: usize,
}

const UNIQUE_ID: &[&str] = &["uid", "uniqueid", "id"];
const NAME: &[&str] = &["person", "name", "staff", "player"];
const STATUS: &[&str] = &["status", "inf"];
const PREFERRED_JOB: &[&str] = &["preferredjob", "job", "role"];
const CLUB: &[&str] = &["club"];
const PERSONALITY: &[&str] = &["personality"];
const EU_NATIONAL: &[&str] = &["eunational", "eu"];
const AGE: &[&str] = &["age"];
const NATIONALITY: &[&str] = &["nationality", "nat"];

fn normalize_header(h: &str) -> String {
    h.chars().flat_map(char::to_lowercase).filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect()
}

/// Parse a Staff view CSV export (FM26 words or 1-20 numbers, `,` or `;` delimited, any FM language).
pub fn parse_staff_csv(csv: &str) -> StaffParseResult {
    // An export from FM in another language reads as the English one.
    let english = english_export(csv);
    let mut lines = csv_lines(&english);
    let Some(header) = lines.next() else { return StaffParseResult::default() };

    let delimiter = detect_delimiter(header);
    let mut cells: Vec<Cow<str>> = Vec::new();
    split_csv_line_into(header, delimiter, &mut cells);
    let mut index: HashMap<String, usize> = HashMap::new();
    for (i, h) in cells.iter().enumerate() {
        index.entry(normalize_header(h)).or_insert(i);
    }
    let find = |aliases: &[&str]| aliases.iter().find_map(|a| index.get(*a).copied());

    let (m_uid, m_name, m_status, m_job, m_club, m_pers, m_eu, m_age, m_nat) = (
        find(UNIQUE_ID),
        find(NAME),
        find(STATUS),
        find(PREFERRED_JOB),
        find(CLUB),
        find(PERSONALITY),
        find(EU_NATIONAL),
        find(AGE),
        find(NATIONALITY),
    );
    let attr_index: Vec<(StaffAttributeKey, Option<usize>)> =
        STAFF_ATTRIBUTES.iter().map(|a| (a.key, find(a.headers))).collect();
    let columns: Vec<StaffAttributeKey> = attr_index.iter().filter(|(_, i)| i.is_some()).map(|(k, _)| *k).collect();
    // Player exports share Determination; a staff export names several staff-only attributes.
    let is_staff_export = columns.iter().filter(|k| **k != StaffAttributeKey::Determination).count() >= 3;

    let mut seen: HashSet<String> = HashSet::new();
    let mut staff = Vec::new();
    let mut duplicates = 0;
    for line in lines {
        split_csv_line_into(line, delimiter, &mut cells);
        let get = |i: Option<usize>| -> &str { i.and_then(|i| cells.get(i)).map(|c| js_trim(c)).unwrap_or("") };

        let name = get(m_name);
        if name.is_empty() {
            continue;
        }
        let uid = get(m_uid);
        let unique_id = if uid.is_empty() { format!("{name}|{}", get(m_club)) } else { uid.to_string() };
        if !seen.insert(unique_id.clone()) {
            duplicates += 1;
            continue;
        }

        let mut attributes = StaffAttributes::default();
        for &(key, i) in &attr_index {
            attributes[key] = i.and_then(|i| cells.get(i)).and_then(|c| parse_staff_rating(Some(c)));
        }

        let age_raw = js_number(get(m_age));
        let eu = get(m_eu).to_lowercase();
        staff.push(StaffMember {
            unique_id,
            name: name.to_string(),
            status: get(m_status).to_string(),
            preferred_job: get(m_job).to_string(),
            club: get(m_club).to_string(),
            personality: get(m_pers).to_string(),
            eu_national: eu == "yes" || eu == "true",
            age: if age_raw.is_finite() && age_raw > 0.0 {
                Some(age_raw.round().min(u16::MAX as f64) as u16)
            } else {
                None
            },
            nationality: get(m_nat).to_string(),
            attributes,
        });
    }
    StaffParseResult { staff, columns, is_staff_export, duplicates }
}

/// No club, or FM's FrA (free agent) status.
pub fn is_free_agent(s: &StaffMember) -> bool {
    if s.club.is_empty() {
        return true;
    }
    let b = s.status.as_bytes();
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    (0..b.len().saturating_sub(2)).any(|i| {
        b[i..i + 3].eq_ignore_ascii_case(b"fra") && (i == 0 || !word(b[i - 1])) && (i + 3 == b.len() || !word(b[i + 3]))
    })
}
