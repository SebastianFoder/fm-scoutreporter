//! FM player exports to [`PlayerAttributes`] (port of parser/csv-parser.ts).

use crate::attributes::AttributeKey::{self, *};
use crate::parser::csv_utils::{csv_lines, detect_delimiter, split_csv_line_into};
use crate::parser::export_locale::english_export;
use crate::player::PlayerAttributes;
use crate::util::{js_round, js_trim};
use std::borrow::Cow;
use std::collections::HashMap;

/// A numeric column's target: an attribute, or the age.
#[derive(Clone, Copy, PartialEq, Eq)]
enum NumField {
    Attr(AttributeKey),
    Age,
}

/// Header (normalised) to numeric field, in the TypeScript object's order.
const NUMERIC_COLUMNS: [(&str, NumField); 50] = [
    ("crossing", NumField::Attr(Crossing)),
    ("handling", NumField::Attr(Handling)),
    ("concentration", NumField::Attr(Concentration)),
    ("aggression", NumField::Attr(Aggression)),
    ("leadership", NumField::Attr(Leadership)),
    ("positioning", NumField::Attr(Positioning)),
    ("teamwork", NumField::Attr(TeamWork)),
    ("acceleration", NumField::Attr(Acceleration)),
    ("penaltytaking", NumField::Attr(PenaltyTaking)),
    ("age", NumField::Age),
    ("technique", NumField::Attr(Technique)),
    ("tackling", NumField::Attr(Tackling)),
    ("heading", NumField::Attr(Heading)),
    ("marking", NumField::Attr(Marking)),
    ("longthrows", NumField::Attr(LongThrows)),
    ("pace", NumField::Attr(Pace)),
    ("corners", NumField::Attr(Corners)),
    ("stamina", NumField::Attr(Stamina)),
    ("strength", NumField::Attr(Strength)),
    ("reflexes", NumField::Attr(Reflexes)),
    ("naturalfitness", NumField::Attr(NaturalFitness)),
    ("balance", NumField::Attr(Balance)),
    ("jumpingreach", NumField::Attr(JumpingReach)),
    ("agility", NumField::Attr(Agility)),
    ("workrate", NumField::Attr(WorkRate)),
    ("decisions", NumField::Attr(Decisions)),
    ("determination", NumField::Attr(Determination)),
    ("rushingouttendency", NumField::Attr(RushingOutTendency)),
    ("rushingout", NumField::Attr(RushingOutTendency)),
    ("anticipation", NumField::Attr(Anticipation)),
    ("composure", NumField::Attr(Composure)),
    ("bravery", NumField::Attr(Bravery)),
    ("throwing", NumField::Attr(Throwing)),
    ("punching", NumField::Attr(Punching)),
    ("punchingtendency", NumField::Attr(Punching)),
    ("oneonones", NumField::Attr(OneOnOnes)),
    ("kicking", NumField::Attr(Kicking)),
    ("eccentricity", NumField::Attr(Eccentricity)),
    ("dribbling", NumField::Attr(Dribbling)),
    ("freekicktaking", NumField::Attr(FreeKickTaking)),
    ("finishing", NumField::Attr(Finishing)),
    ("firsttouch", NumField::Attr(FirstTouch)),
    ("flair", NumField::Attr(Flair)),
    ("longshots", NumField::Attr(LongShots)),
    ("offtheball", NumField::Attr(OffTheBall)),
    ("passing", NumField::Attr(Passing)),
    ("vision", NumField::Attr(Vision)),
    ("commandofarea", NumField::Attr(CommandOfArea)),
    ("communication", NumField::Attr(Communication)),
    ("aerialreach", NumField::Attr(AerialReach)),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum OptField {
    Professionalism,
    CurrentAbility,
    PotentialAbility,
}

const OPTIONAL_NUMERIC_COLUMNS: [(&str, OptField); 5] = [
    ("professionalism", OptField::Professionalism),
    ("ca", OptField::CurrentAbility),
    ("currentability", OptField::CurrentAbility),
    ("pa", OptField::PotentialAbility),
    ("potentialability", OptField::PotentialAbility),
];

/// Column order of the Standard view (SCOUT REPORTER Standard), used when a header can't be matched.
const V1_ORDER: [&str; 57] = [
    "player",
    "crossing",
    "handling",
    "concentration",
    "aggression",
    "leadership",
    "positioning",
    "teamwork",
    "acceleration",
    "penaltytaking",
    "expires",
    "wage",
    "rightfoot",
    "leftfoot",
    "age",
    "eunational",
    "position",
    "uniqueid",
    "technique",
    "tackling",
    "heading",
    "marking",
    "longthrows",
    "pace",
    "corners",
    "stamina",
    "strength",
    "reflexes",
    "naturalfitness",
    "balance",
    "jumpingreach",
    "agility",
    "workrate",
    "decisions",
    "determination",
    "rushingouttendency",
    "anticipation",
    "composure",
    "bravery",
    "throwing",
    "punching",
    "oneonones",
    "kicking",
    "eccentricity",
    "dribbling",
    "freekicktaking",
    "finishing",
    "firsttouch",
    "flair",
    "longshots",
    "offtheball",
    "passing",
    "vision",
    "commandofarea",
    "transfervalue",
    "communication",
    "aerialreach",
];

/// `h.toLowerCase().replace(/[^a-z0-9]/g, "")` plus the aliases (salary, name, uid).
pub(crate) fn normalize_header(h: &str) -> String {
    let n: String = if h.is_ascii() {
        h.bytes().filter(u8::is_ascii_alphanumeric).map(|b| b.to_ascii_lowercase() as char).collect()
    } else {
        h.chars().flat_map(char::to_lowercase).filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect()
    };
    match n.as_str() {
        "salary" => "wage".into(),
        "name" => "player".into(),
        "uid" => "uniqueid".into(),
        _ => n,
    }
}

/// `\d+(?:[.,]\d+)?` at the start of `s`: its byte length, or 0.
fn number_len(s: &[u8]) -> usize {
    let int = s.iter().take_while(|b| b.is_ascii_digit()).count();
    if int == 0 {
        return 0;
    }
    if s.len() > int + 1 && (s[int] == b'.' || s[int] == b',') {
        let frac = s[int + 1..].iter().take_while(|b| b.is_ascii_digit()).count();
        if frac > 0 {
            return int + 1 + frac;
        }
    }
    int
}

/// `Number(s.replace(",", "."))` for a matched number.
fn to_number(s: &str) -> f64 {
    if s.contains(',') { s.replacen(',', ".", 1).parse().unwrap_or(f64::NAN) } else { s.parse().unwrap_or(f64::NAN) }
}

/// One attribute (or age) cell: (value, estimated). Exact values are whole numbers on FM's scale. A
/// range counts as its midpoint, rounded like the rest of scoring (13.5 to 14). A cell with no number
/// ("-", "?", blank) stays 0: scoring has no "missing" path. Both are flagged as estimated.
fn attribute_cell(v: &str) -> (f64, bool) {
    let b = v.as_bytes();
    let n1 = number_len(b);
    if n1 > 0 && n1 == b.len() {
        return (js_round(to_number(v)), false);
    }
    // "12-15", "12 - 15", "12–15": FM shows partly scouted attributes as a range.
    if n1 > 0 {
        let rest = v[n1..].trim_start_matches(char::is_whitespace);
        let rest = rest.strip_prefix('-').or_else(|| rest.strip_prefix('\u{2013}'));
        if let Some(rest) = rest {
            let rest = rest.trim_start_matches(char::is_whitespace);
            let n2 = number_len(rest.as_bytes());
            if n2 > 0 && n2 == rest.len() {
                return (js_round((to_number(&v[..n1]) + to_number(rest)) / 2.0), true);
            }
        }
    }
    // Anything else: the first number in it, if any, and not trusted as exact.
    for i in 0..b.len() {
        if b[i].is_ascii_digit() {
            let n = number_len(&b[i..]);
            return (js_round(to_number(&v[i..i + n])), true);
        }
    }
    (0.0, true)
}

/// CA/PA/Professionalism: None when missing, hidden ("-", "?") or a range FM shows for unknown values.
fn optional_numeric(v: Option<&str>) -> Option<f64> {
    let t = js_trim(v?);
    let digits = t.strip_prefix('-').unwrap_or(t);
    let (int, frac) = match digits.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (digits, None),
    };
    let ok = !int.is_empty()
        && int.bytes().all(|b| b.is_ascii_digit())
        && frac.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()));
    if !ok {
        return None;
    }
    let n: f64 = t.parse().ok()?;
    if n.is_finite() && n > 0.0 { Some(n) } else { None }
}

/// Clamp a parsed number into an integer field.
fn to_u8(v: f64) -> u8 {
    if v.is_nan() { 0 } else { v.clamp(0.0, 255.0) as u8 }
}

/// Parse a player export (Standard or Hidden Attributes view, FM26 `;` or FM27 `,`, any FM language).
pub fn parse_players_csv(csv: &str) -> Vec<PlayerAttributes> {
    // An export from FM in another language reads as the English one.
    let english = english_export(csv);
    let mut lines = csv_lines(&english);
    let Some(header_line) = lines.next() else { return Vec::new() };

    // FM26 exports are `;`-delimited, FM27 exports are `,`-delimited (and call "Wage" "Salary").
    // Columns are matched by header so both the Standard and Hidden Attributes views work.
    let delimiter = detect_delimiter(header_line);
    let mut cells: Vec<Cow<str>> = Vec::new();
    split_csv_line_into(header_line, delimiter, &mut cells);
    let headers: Vec<String> = cells.iter().map(|h| normalize_header(h)).collect();
    let mut index: HashMap<&str, usize> = HashMap::new();
    for (i, h) in headers.iter().enumerate() {
        index.entry(h.as_str()).or_insert(i);
    }
    // Fall back to the Standard view fixed order for anything the header didn't name.
    if headers.len() == V1_ORDER.len() {
        for (i, h) in V1_ORDER.iter().enumerate() {
            index.entry(h).or_insert(i);
        }
    }

    // Which column fills each numeric field is the same for every row, so it is worked out once. Two
    // headers can alias one field (e.g. "Rushing Out" / "Rushing Out (Tendency)"): the first present wins.
    let mut filled: Vec<NumField> = Vec::new();
    let mut numeric_columns: Vec<(NumField, usize)> = Vec::new();
    for (header, field) in NUMERIC_COLUMNS {
        let Some(&i) = index.get(header) else { continue };
        if filled.contains(&field) {
            continue;
        }
        filled.push(field);
        numeric_columns.push((field, i));
    }
    // Columns the view doesn't have at all stay 0 and are not flagged: that is the file, not the player.
    let optional_columns: Vec<(OptField, usize)> =
        OPTIONAL_NUMERIC_COLUMNS.iter().filter_map(|&(h, f)| index.get(h).map(|&i| (f, i))).collect();
    let col = |h: &str| index.get(h).copied();
    let (c_player, c_expires, c_wage, c_right, c_left, c_eu, c_position, c_uid, c_value) = (
        col("player"),
        col("expires"),
        col("wage"),
        col("rightfoot"),
        col("leftfoot"),
        col("eunational"),
        col("position"),
        col("uniqueid"),
        col("transfervalue"),
    );

    let mut out = Vec::with_capacity(english.len() / 400);
    for line in lines {
        split_csv_line_into(line, delimiter, &mut cells);
        let get = |i: Option<usize>| -> &str { i.and_then(|i| cells.get(i)).map(|c| js_trim(c)).unwrap_or("") };
        let str_or_null = |i: Option<usize>| -> Option<String> {
            let v = get(i);
            if v.is_empty() || v == "N/A" || v == "€0" { None } else { Some(v.to_string()) }
        };

        let mut row = PlayerAttributes {
            player: get(c_player).to_string(),
            expires: get(c_expires).to_string(),
            wage: str_or_null(c_wage),
            right_foot: get(c_right).to_string(),
            left_foot: get(c_left).to_string(),
            eu_national: get(c_eu) == "True",
            position: get(c_position).to_string(),
            unique_id: get(c_uid).to_string(),
            transfer_value_range: str_or_null(c_value),
            ..Default::default()
        };

        let mut estimated: Vec<AttributeKey> = Vec::new();
        for &(field, i) in &numeric_columns {
            let (value, is_estimated) = attribute_cell(cells.get(i).map(|c| js_trim(c)).unwrap_or(""));
            match field {
                NumField::Attr(k) => {
                    row.attrs[k] = to_u8(value);
                    if is_estimated {
                        estimated.push(k);
                    }
                }
                NumField::Age => row.age = if value.is_nan() { 0 } else { value.clamp(0.0, 65535.0) as u16 },
            }
        }
        if !estimated.is_empty() {
            row.estimated_attributes = Some(estimated);
        }
        for &(field, i) in &optional_columns {
            let cell = cells.get(i).map(|c| c.as_ref());
            match field {
                OptField::Professionalism if row.professionalism.is_none() => {
                    row.professionalism = optional_numeric(cell).map(|n| to_u8(js_round(n)));
                }
                OptField::CurrentAbility if row.current_ability.is_none() => {
                    row.current_ability = optional_numeric(cell).map(|n| js_round(n).min(i16::MAX as f64) as i16);
                }
                OptField::PotentialAbility if row.potential_ability.is_none() => {
                    row.potential_ability = optional_numeric(cell).map(|n| js_round(n).min(i16::MAX as f64) as i16);
                }
                _ => {}
            }
        }
        out.push(row);
    }
    out
}
