//! Exports from a Football Manager running in another language (port of parser/export-locale.ts).
//!
//! FM writes the column headers and some values in the game's language ("Abschluss", "V (Z)",
//! "€1.4Mio.", "Kompetent"). The parsers read English, so [`english_export`] turns such an export into
//! the English one FM would have written: same columns, same rows, headers and the values the app
//! calculates with translated back. An English export comes back unchanged.
//!
//! The words come from FM's own language files (export-terms.json, made by
//! scripts/fm-terms/build-export-terms.mjs), embedded and parsed once on first use. Display-only values
//! (foot strength, dates, personality, club names) are left as exported.

use crate::parser::csv_utils::{CsvDelimiter, csv_lines, detect_delimiter, split_csv_line, split_csv_line_into};
use crate::util::{is_js_space, is_letter, js_number, js_number_string, js_round, js_trim, utf16_len};
use indexmap::IndexMap;
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

/// Words by local word (insertion order kept, as in the JSON).
pub type TermMap = IndexMap<String, String>;

/// The English header (normalised) a local header stands for, or several when FM uses one word for
/// several columns.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum HeaderTarget {
    One(String),
    Many(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct MoneyPeriod {
    pub text: String,
    /// "p/w", "p/m" or "p/a".
    pub period: String,
    /// True when the wording comes before the amount.
    pub prefix: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct MoneyTerms {
    /// Number suffix to K, M or B ("Mio." to "M"), or a multiplier ("만" to "10000": Korean counts in
    /// ten thousands). Case matters: Spanish "m" is thousands.
    pub units: Vec<(String, String)>,
    /// Wage-period wording to "p/w", "p/m" or "p/a".
    pub periods: Vec<MoneyPeriod>,
}

/// One FM language's words.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct LanguageTerms {
    /// Normalised local header to normalised English header(s).
    pub headers: IndexMap<String, HeaderTarget>,
    /// Staff rating words ("Kompetent" to "Competent").
    pub ratings: TermMap,
    #[serde(rename = "yesNo")]
    pub yes_no: TermMap,
    /// FM's "N/A" ("n.a.").
    pub na: Vec<String>,
    /// Position letters, upper case: roles ("OM" to "AM") and sides ("Z" to "C").
    pub roles: TermMap,
    pub sides: TermMap,
    /// Squad statuses, lower case ("stammspieler" to "Regular Starter").
    pub statuses: TermMap,
    /// Info column codes ("Ver" to "Inj").
    pub info: TermMap,
    pub money: MoneyTerms,
}

#[derive(Deserialize)]
struct TermsFile {
    #[serde(rename = "englishHeaders")]
    english_headers: Vec<String>,
    views: IndexMap<String, Vec<String>>,
    columns: IndexMap<String, Vec<String>>,
    languages: IndexMap<String, LanguageTerms>,
}

struct Terms {
    english_headers: HashSet<String>,
    views: IndexMap<String, Vec<String>>,
    columns: IndexMap<String, Vec<String>>,
    languages: IndexMap<String, LanguageTerms>,
}

fn terms() -> &'static Terms {
    static TERMS: OnceLock<Terms> = OnceLock::new();
    TERMS.get_or_init(|| {
        let file: TermsFile =
            serde_json::from_str(include_str!("export-terms.json")).expect("export-terms.json is valid");
        Terms {
            english_headers: file.english_headers.into_iter().collect(),
            views: file.views,
            columns: file.columns,
            languages: file.languages,
        }
    })
}

/// Every FM language's words, by FM's name for the language ("Deutsch", "简体中文"), in file order.
pub fn languages() -> &'static IndexMap<String, LanguageTerms> {
    &terms().languages
}

/// A header as a lookup key: letters and digits of any script, lower case.
pub fn header_key(h: &str) -> String {
    if h.is_ascii() {
        return h.bytes().filter(u8::is_ascii_alphanumeric).map(|b| b.to_ascii_lowercase() as char).collect();
    }
    let mut out = String::with_capacity(h.len());
    for c in h.nfkc().flat_map(char::to_lowercase) {
        if is_letter(c) || c.is_numeric() {
            out.push(c);
        }
    }
    out
}

/// Columns whose values get translated, by English header key.
const POSITION_COLUMNS: [&str; 3] = ["position", "bestpos", "picked"];
const MONEY_COLUMNS: [&str; 3] = ["wage", "salary", "transfervalue"];
const YES_NO_COLUMNS: [&str; 1] = ["eunational"];
const STATUS_COLUMNS: [&str; 1] = ["playingtime"];
const INFO_COLUMNS: [&str; 1] = ["inf"];
/// FM's position letters in English: a "Picked" value without one is a bench spot.
const ENGLISH_ROLES: [&str; 7] = ["GK", "D", "WB", "DM", "M", "AM", "ST"];
/// Staff view rating columns: abbreviations and full names (staff/staff_attributes.rs headers).
const RATING_COLUMNS: &[&str] = &[
    "att",
    "attacking",
    "def",
    "defending",
    "fit",
    "fitness",
    "gk",
    "goalkeeping",
    "pos",
    "possession",
    "set",
    "setpieces",
    "tco",
    "tactical",
    "tec",
    "technical",
    "yng",
    "workingwithyoungsters",
    "ada",
    "adaptability",
    "det",
    "determination",
    "auth",
    "authority",
    "discipline",
    "mgm",
    "manmanagement",
    "peoplemanagement",
    "mot",
    "motivating",
    "jca",
    "judgingplayerability",
    "judgingability",
    "jpa",
    "judgingplayerpotential",
    "judgingpotential",
    "judsa",
    "judgingstaffability",
    "neg",
    "negotiating",
    "tct",
    "tacticalknowledge",
    "anad",
    "analysingdata",
    "phy",
    "physiotherapy",
    "sps",
    "sportsscience",
];

fn is_rating_column(key: &str) -> bool {
    RATING_COLUMNS.contains(&key)
}

/// The FM languages an export's header is in, or none for English (or one we can't tell). The
/// language with the most headers that are not English headers wins; it needs a few, so an English
/// export with an odd column never counts as German. Languages with the same headers all match
/// (European and Latin American Spanish): their words are read together.
pub fn detect_export_languages<S: AsRef<str>>(headers: &[S]) -> Vec<&'static str> {
    let t = terms();
    let keys: Vec<String> = headers
        .iter()
        .map(|h| header_key(h.as_ref()))
        .filter(|k| !k.is_empty() && !t.english_headers.contains(k))
        .collect();
    let mut best: Vec<&'static str> = Vec::new();
    let mut best_count = 2;
    for (language, lt) in &t.languages {
        let count = keys.iter().filter(|k| lt.headers.contains_key(k.as_str())).count();
        if count > best_count {
            best = vec![language.as_str()];
            best_count = count;
        } else if count == best_count && !best.is_empty() {
            best.push(language.as_str());
        }
    }
    best
}

/// The first of [`detect_export_languages`], or None for English.
pub fn detect_export_language<S: AsRef<str>>(headers: &[S]) -> Option<&'static str> {
    detect_export_languages(headers).first().copied()
}

/// Several languages' words as one (the first language's word wins).
fn merge_terms(names: &[&str]) -> LanguageTerms {
    let langs = languages();
    let all: Vec<&LanguageTerms> = names.iter().map(|n| &langs[*n]).collect();
    // Object.assign({}, ...reversed): keys in the order the last language has them, values from the first.
    fn merge<V: Clone>(maps: Vec<&IndexMap<String, V>>) -> IndexMap<String, V> {
        let mut out = IndexMap::new();
        for m in maps.into_iter().rev() {
            for (k, v) in m {
                out.insert(k.clone(), v.clone());
            }
        }
        out
    }
    let mut na: Vec<String> = Vec::new();
    for t in &all {
        for w in &t.na {
            if !na.contains(w) {
                na.push(w.clone());
            }
        }
    }
    LanguageTerms {
        headers: merge(all.iter().map(|t| &t.headers).collect()),
        ratings: merge(all.iter().map(|t| &t.ratings).collect()),
        yes_no: merge(all.iter().map(|t| &t.yes_no).collect()),
        na,
        roles: merge(all.iter().map(|t| &t.roles).collect()),
        sides: merge(all.iter().map(|t| &t.sides).collect()),
        statuses: merge(all.iter().map(|t| &t.statuses).collect()),
        info: merge(all.iter().map(|t| &t.info).collect()),
        money: MoneyTerms {
            units: all.iter().flat_map(|t| t.money.units.iter().cloned()).collect(),
            periods: all.iter().flat_map(|t| t.money.periods.iter().cloned()).collect(),
        },
    }
}

/// The sides in a position's brackets, in English: "LZ" to "LC". Most languages use one letter per
/// side; Turkish uses up to two ("SğSlM" is Sğ, Sl and M: "RLC"), so the longest known code goes first.
fn english_sides(value: &str, sides: &TermMap) -> String {
    let mut codes: Vec<(&String, &String)> = sides.iter().collect();
    codes.sort_by_key(|(code, _)| std::cmp::Reverse(utf16_len(code)));
    let upper = js_trim(value).to_uppercase();
    let mut rest: &str = &upper;
    let mut out = String::new();
    while !rest.is_empty() {
        match codes.iter().find(|(code, _)| rest.starts_with(code.as_str())) {
            Some((code, english)) => {
                out.push_str(english);
                rest = &rest[code.len()..];
            }
            None => {
                let c = rest.chars().next().unwrap_or_default();
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    out
}

/// `^([^\s()]+)\s*(?:\(([^)]*)\))?$`: the roles part and, when bracketed, the sides part.
fn split_position_token(token: &str) -> Option<(&str, Option<&str>)> {
    let roles_end = token.find(|c: char| c.is_whitespace() || c == '(' || c == ')').unwrap_or(token.len());
    if roles_end == 0 {
        return None;
    }
    let roles = &token[..roles_end];
    let rest = token[roles_end..].trim_start_matches(char::is_whitespace);
    if rest.is_empty() {
        return Some((roles, None));
    }
    let inner = rest.strip_prefix('(')?;
    let close = inner.find(')')?;
    if close + 1 != inner.len() {
        return None;
    }
    Some((roles, Some(&inner[..close])))
}

/// "OM (LZ), ST (Z)" to "AM (LC), ST (C)". A token that isn't a position is kept as it is.
pub fn english_position(value: &str, roles: &TermMap, sides: &TermMap) -> String {
    let mut out = String::with_capacity(value.len());
    for (i, raw) in value.split(',').enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let token = js_trim(raw);
        let Some((role_part, side_part)) = split_position_token(token) else {
            out.push_str(token);
            continue;
        };
        for (j, r) in role_part.split('/').enumerate() {
            if j > 0 {
                out.push('/');
            }
            match roles.get(&r.to_uppercase()) {
                Some(english) => out.push_str(english),
                None => out.push_str(r),
            }
        }
        if let Some(s) = side_part {
            out.push_str(" (");
            out.push_str(&english_sides(s, sides));
            out.push(')');
        }
    }
    out
}

/// An amount the way FM writes it in English: 14700 to "14.7K", 1400000 to "1.4M".
fn short_amount(n: f64) -> String {
    let round = |x: f64| js_number_string(js_round(x * 1000.0) / 1000.0);
    if n >= 1e9 {
        format!("{}B", round(n / 1e9))
    } else if n >= 1e6 {
        format!("{}M", round(n / 1e6))
    } else if n >= 1e3 {
        format!("{}K", round(n / 1e3))
    } else {
        round(n)
    }
}

/// `/^\d{1,3}([.,]\d{3})+$/`: a separator before exactly three digits groups thousands.
fn is_grouped_thousands(n: &str) -> bool {
    let groups: Vec<&str> = n.split(['.', ',']).collect();
    groups.len() >= 2
        && (1..=3).contains(&groups[0].len())
        && groups.iter().all(|g| g.bytes().all(|b| b.is_ascii_digit()))
        && groups[1..].iter().all(|g| g.len() == 3)
}

/// "€1.4Mio." to "€1.4M", "€675/W." to "€675 p/w", "주급 €3K" to "€3K p/w", "€140m" (Spanish) to
/// "€140K", "€14만" (Korean, ten thousands) to "€140K".
pub fn english_money(value: &str, money: &MoneyTerms) -> String {
    let mut s: String = js_trim(value).to_string();
    let mut period: Option<&str> = None;
    let mut periods: Vec<&MoneyPeriod> = money.periods.iter().collect();
    periods.sort_by_key(|p| std::cmp::Reverse(utf16_len(&p.text)));
    for p in periods {
        if p.prefix && s.starts_with(p.text.as_str()) {
            s = js_trim(&s[p.text.len()..]).to_string();
            period = Some(&p.period);
            break;
        }
        if !p.prefix && s.ends_with(p.text.as_str()) {
            s = if p.text.is_empty() { String::new() } else { js_trim(&s[..s.len() - p.text.len()]).to_string() };
            period = Some(&p.period);
            break;
        }
    }
    // All units in one pass, so a unit already made English is not read again: Indonesian "Jt" is M
    // (million) and its "M" is B (miliar), so "€1.2Jt" must not become "€1.2M" and then "€1.2B".
    // Longest first, so "Mio." is matched before "M", and "백만" (million) before "만".
    let mut units: IndexMap<&str, &str> = IndexMap::new();
    for (k, v) in &money.units {
        units.insert(k.as_str(), v.as_str());
    }
    if !units.is_empty() {
        let mut locals: Vec<&str> = units.keys().copied().collect();
        locals.sort_by_key(|l| std::cmp::Reverse(utf16_len(l)));
        s = replace_units(&s, &locals, &units);
    }
    let s = normalise_dashes(&s);
    match period {
        Some(p) => format!("{s} {p}"),
        None => s,
    }
}

/// `s.replace(/(\d[\d.,]*)\s*(locals)(?![\p{L}])/gu, ...)`.
fn replace_units(s: &str, locals: &[&str], units: &IndexMap<&str, &str>) -> String {
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len() + 8);
    let mut i = 0;
    'outer: while i < b.len() {
        if b[i].is_ascii_digit() {
            let run = 1 + b[i + 1..].iter().take_while(|c| c.is_ascii_digit() || **c == b'.' || **c == b',').count();
            for n_len in (1..=run).rev() {
                let n_end = i + n_len;
                // Whitespace after the number: try the longest run first, as the regex does.
                let mut ws_ends = vec![n_end];
                for (off, c) in s[n_end..].char_indices() {
                    if !c.is_whitespace() {
                        break;
                    }
                    ws_ends.push(n_end + off + c.len_utf8());
                }
                for &w_end in ws_ends.iter().rev() {
                    for local in locals {
                        if !s[w_end..].starts_with(local) {
                            continue;
                        }
                        let end = w_end + local.len();
                        if s[end..].chars().next().is_some_and(is_letter) {
                            continue;
                        }
                        let n = &s[i..n_end];
                        let unit = units[local];
                        if !unit.as_bytes().first().is_some_and(u8::is_ascii_digit) {
                            out.push_str(n);
                            out.push_str(unit);
                        } else {
                            // A multiplier: "1.47만" is 1.47 x 10,000, "1.200만" is 1,200 x 10,000 (FM writes
                            // about three significant digits, so a separator before exactly three digits
                            // groups thousands).
                            let number: String = if is_grouped_thousands(n) {
                                n.chars().filter(|c| *c != '.' && *c != ',').collect()
                            } else {
                                n.replacen(',', ".", 1)
                            };
                            out.push_str(&short_amount(js_number(&number) * js_number(unit)));
                        }
                        i = end;
                        continue 'outer;
                    }
                }
            }
        }
        let c = s[i..].chars().next().unwrap_or_default();
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// `s.replace(/\s*–\s*/g, " - ")`.
fn normalise_dashes(s: &str) -> String {
    if !s.contains('\u{2013}') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 2);
    let mut pending = String::new();
    let mut skip_ws = false;
    for c in s.chars() {
        if c == '\u{2013}' {
            pending.clear();
            out.push_str(" - ");
            skip_ws = true;
        } else if c.is_whitespace() {
            if !skip_ws {
                pending.push(c);
            }
        } else {
            skip_ws = false;
            out.push_str(&pending);
            pending.clear();
            out.push(c);
        }
    }
    out.push_str(&pending);
    out
}

/// The English header for each column. FM uses some words for two columns: Italian "Posizione" is
/// Positioning and Position, Norwegian "Mot" is Bravery for players and Motivating for staff. Such a
/// header becomes the first of its columns no other header has claimed, preferring the ones in the
/// view the export is (the view most of its other headers belong to), in that view's column order.
fn english_headers(headers: &[String], lt: &LanguageTerms) -> Vec<String> {
    let t = terms();
    let targets: Vec<Option<&HeaderTarget>> = headers.iter().map(|h| lt.headers.get(&header_key(h))).collect();
    let mut out: Vec<Option<String>> = targets
        .iter()
        .zip(headers)
        .map(|(target, h)| match target {
            None => Some(h.clone()),
            Some(HeaderTarget::One(e)) => Some(e.clone()),
            Some(HeaderTarget::Many(_)) => None,
        })
        .collect();
    let mut used: IndexMap<String, ()> = IndexMap::new();
    for h in out.iter().flatten() {
        used.insert(header_key(h), ());
    }
    let mut tally: IndexMap<&str, usize> = IndexMap::new();
    for h in used.keys() {
        if let Some(views) = t.views.get(h) {
            for v in views {
                *tally.entry(v.as_str()).or_insert(0) += 1;
            }
        }
    }
    let mut ranked: Vec<(&str, usize)> = tally.into_iter().collect();
    ranked.sort_by_key(|v| std::cmp::Reverse(v.1));
    let view: Option<&str> = ranked.first().map(|v| v.0);
    let empty: Vec<String> = Vec::new();
    let order: &Vec<String> = view.and_then(|v| t.columns.get(v)).unwrap_or(&empty);
    let rank = |h: &str| -> usize {
        match order.iter().position(|x| x == h) {
            Some(i) => i,
            None => {
                let in_view = t.views.get(h).is_some_and(|vs| vs.iter().any(|v| v == view.unwrap_or("")));
                order.len() + if in_view { 0 } else { 1000 }
            }
        }
    };

    for (i, target) in targets.iter().enumerate() {
        let Some(HeaderTarget::Many(options)) = target else { continue };
        let free: Vec<&String> = options.iter().filter(|h| !used.contains_key(h.as_str())).collect();
        let mut pool: Vec<&String> = if free.is_empty() { options.iter().collect() } else { free };
        pool.sort_by_key(|h| rank(h));
        let Some(pick) = pool.first() else { continue };
        used.insert((*pick).clone(), ());
        out[i] = Some((*pick).clone());
    }
    out.into_iter().map(Option::unwrap_or_default).collect()
}

/// The team sheet column: a position the player is picked at ("V (R)" to "D (R)"), or a bench spot,
/// which languages write as a code or word and a number ("S1", "E1", "补1", Japanese "交 1", Arabic
/// "بديل 1"; Danish just "U"). A word and a number is never a position (those have no numbers); a code
/// alone is the bench when it isn't a position. Bench spots become "S1", "S2"... as in English ("S"
/// alone when there is no number).
pub fn english_picked(value: &str, roles: &TermMap, sides: &TermMap) -> String {
    let v = js_trim(value);
    if let Some((word, number)) = bench_spot(v) {
        let upper = word.to_uppercase();
        let role = roles.get(&upper).map(String::as_str).unwrap_or(&upper);
        if !number.is_empty() || !ENGLISH_ROLES.contains(&role) {
            return format!("S{number}");
        }
    }
    english_position(v, roles, sides)
}

/// `/^(\p{L}+)\s?(\d{1,2})$/u` or `/^(\p{L}{1,3})()$/u`.
fn bench_spot(v: &str) -> Option<(&str, &str)> {
    let letters_end = v.char_indices().find(|(_, c)| !is_letter(*c)).map(|(i, _)| i).unwrap_or(v.len());
    if letters_end == 0 {
        return None;
    }
    let word = &v[..letters_end];
    let rest = &v[letters_end..];
    if rest.is_empty() {
        return if word.chars().count() <= 3 { Some((word, "")) } else { None };
    }
    let digits = match rest.chars().next() {
        Some(c) if c.is_whitespace() => &rest[c.len_utf8()..],
        _ => rest,
    };
    if (1..=2).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit()) {
        return Some((word, digits));
    }
    None
}

fn quote(cell: &str, delimiter: CsvDelimiter, out: &mut String) {
    if cell.contains(delimiter.as_char()) || cell.contains('"') {
        out.push('"');
        out.push_str(&cell.replace('"', "\"\""));
        out.push('"');
    } else {
        out.push_str(cell);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Picked,
    Position,
    Money,
    YesNo,
    Status,
    Rating,
    Info,
}

/// The export as the English FM would have written it. Headers become their English (normalised)
/// names, which the parsers match by anyway; position, money, yes/no, rating and status values are
/// translated. An English export, or one in a language we can't tell, comes back as it was.
pub fn english_export(csv: &str) -> Cow<'_, str> {
    let mut lines = csv_lines(csv);
    let Some(first) = lines.next() else { return Cow::Borrowed(csv) };
    let delimiter = detect_delimiter(first);
    let headers = split_csv_line(first, delimiter);
    let names = detect_export_languages(&headers);
    if names.is_empty() {
        return Cow::Borrowed(csv);
    }
    let merged;
    let lt: &LanguageTerms = if names.len() == 1 {
        &languages()[names[0]]
    } else {
        merged = merge_terms(&names);
        &merged
    };

    let english = english_headers(&headers, lt);
    let kinds: Vec<Option<Kind>> = english
        .iter()
        .map(|h| {
            let key = header_key(h);
            let k = key.as_str();
            // Before the position columns, which include it: Picked also holds bench spots ("E1", "补1").
            if k == "picked" {
                Some(Kind::Picked)
            } else if POSITION_COLUMNS.contains(&k) {
                Some(Kind::Position)
            } else if MONEY_COLUMNS.contains(&k) {
                Some(Kind::Money)
            } else if YES_NO_COLUMNS.contains(&k) {
                Some(Kind::YesNo)
            } else if STATUS_COLUMNS.contains(&k) {
                Some(Kind::Status)
            } else if is_rating_column(k) {
                Some(Kind::Rating)
            } else if INFO_COLUMNS.contains(&k) {
                Some(Kind::Info)
            } else {
                None
            }
        })
        .collect();

    let d = delimiter.as_char();
    let mut out = String::with_capacity(csv.len() + csv.len() / 8);
    for (i, h) in english.iter().enumerate() {
        if i > 0 {
            out.push(d);
        }
        quote(h, delimiter, &mut out);
    }
    let mut cells = Vec::new();
    for line in lines {
        out.push('\n');
        split_csv_line_into(line, delimiter, &mut cells);
        for (i, raw) in cells.iter().enumerate() {
            if i > 0 {
                out.push(d);
            }
            // FM's Chinese puts zero-width spaces (U+200B) in words as line-break hints; a value may
            // keep them, the words we look up don't.
            let cell: Cow<str> =
                if raw.contains('\u{200b}') { Cow::Owned(raw.replace('\u{200b}', "")) } else { Cow::Borrowed(raw) };
            let value: Cow<str> = if lt.na.iter().any(|n| *n == *cell) {
                Cow::Borrowed("N/A")
            } else {
                match kinds.get(i).copied().flatten() {
                    Some(Kind::Position) => Cow::Owned(english_position(&cell, &lt.roles, &lt.sides)),
                    Some(Kind::Money) => Cow::Owned(english_money(&cell, &lt.money)),
                    Some(Kind::YesNo) => {
                        lt.yes_no.get(cell.as_ref()).map(|s| Cow::Borrowed(s.as_str())).unwrap_or(cell)
                    }
                    Some(Kind::Rating) => {
                        lt.ratings.get(cell.as_ref()).map(|s| Cow::Borrowed(s.as_str())).unwrap_or(cell)
                    }
                    Some(Kind::Status) => {
                        lt.statuses.get(&cell.to_lowercase()).map(|s| Cow::Borrowed(s.as_str())).unwrap_or(cell)
                    }
                    Some(Kind::Info) => Cow::Owned(
                        split_info(&cell)
                            .iter()
                            .map(|code| lt.info.get(*code).map(String::as_str).unwrap_or(code))
                            .collect::<Vec<_>>()
                            .join(", "),
                    ),
                    Some(Kind::Picked) => Cow::Owned(english_picked(&cell, &lt.roles, &lt.sides)),
                    None => cell,
                }
            };
            quote(&value, delimiter, &mut out);
        }
    }
    Cow::Owned(out)
}

/// `cell.split(/\s*,\s*/)`.
fn split_info(cell: &str) -> Vec<&str> {
    let parts: Vec<&str> = cell.split(',').collect();
    let n = parts.len();
    parts
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            let p = if i > 0 { p.trim_start_matches(is_js_space) } else { p };
            if i + 1 < n { p.trim_end_matches(is_js_space) } else { p }
        })
        .collect()
}
