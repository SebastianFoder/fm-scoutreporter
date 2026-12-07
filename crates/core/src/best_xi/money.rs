//! Money strings as FM prints them: "€250K - €2.5M", "€140K", "€1.9K p/w", "Not for Sale" (port of
//! best-xi/money.ts).

use crate::util::{js_number, js_number_string, js_round, js_to_fixed};
use serde::{Deserialize, Serialize};

fn unit_value(u: u8) -> f64 {
    match u.to_ascii_uppercase() {
        b'K' => 1e3,
        b'M' => 1e6,
        _ => 1e9,
    }
}

fn is_unit(c: u8) -> bool {
    matches!(c.to_ascii_uppercase(), b'K' | b'M' | b'B')
}

/// `/(\d[\d.,]*)\s*([KMB])?(?![a-z])/i`: the first amount, as (digits, unit), with the regex's
/// backtracking ("€2.5Mio" reads as "2." with no unit, as in the TypeScript code).
fn match_amount(text: &str) -> Option<(&str, Option<u8>)> {
    let b = text.as_bytes();
    for i in 0..b.len() {
        if !b[i].is_ascii_digit() {
            continue;
        }
        let run = 1 + b[i + 1..].iter().take_while(|c| c.is_ascii_digit() || **c == b'.' || **c == b',').count();
        for n_len in (1..=run).rev() {
            let n_end = i + n_len;
            let mut ws_ends = vec![n_end];
            for (off, c) in text[n_end..].char_indices() {
                if !c.is_whitespace() {
                    break;
                }
                ws_ends.push(n_end + off + c.len_utf8());
            }
            for &w in ws_ends.iter().rev() {
                let not_letter_at = |p: usize| !b.get(p).is_some_and(u8::is_ascii_alphabetic);
                if b.get(w).is_some_and(|c| is_unit(*c)) && not_letter_at(w + 1) {
                    return Some((&text[i..n_end], Some(b[w])));
                }
                if not_letter_at(w) {
                    return Some((&text[i..n_end], None));
                }
            }
        }
    }
    None
}

/// `/^\d{1,3}(SEP\d{3})+$/`.
fn grouped(s: &str, sep: char) -> bool {
    let parts: Vec<&str> = s.split(sep).collect();
    parts.len() >= 2
        && (1..=3).contains(&parts[0].len())
        && parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()))
        && parts[1..].iter().all(|p| p.len() == 3)
}

fn to_number(digits: &str, has_unit: bool) -> f64 {
    let s = digits.trim_end_matches(['.', ',']);
    let has_comma = s.contains(',');
    let has_dot = s.contains('.');
    let s: String = if has_comma && has_dot {
        // The last separator is the decimal one: "1,250.5" or "1.250,5".
        if s.rfind(',') > s.rfind('.') { s.replace('.', "").replacen(',', ".", 1) } else { s.replace(',', "") }
    } else if has_comma {
        if has_unit || !grouped(s, ',') { s.replacen(',', ".", 1) } else { s.replace(',', "") }
    } else if has_dot && !has_unit && grouped(s, '.') {
        s.replace('.', "")
    } else {
        s.to_string()
    };
    js_number(&s)
}

/// First amount in the text ("€2.5M" to 2500000), or None when there is none.
pub fn parse_money(text: &str) -> Option<f64> {
    let (digits, unit) = match_amount(text)?;
    let n = to_number(digits, unit.is_some());
    if !n.is_finite() {
        return None;
    }
    Some(n * unit.map(unit_value).unwrap_or(1.0))
}

/// A transfer value as the export gives it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TransferValue {
    /// No value in the export ("€0" / blank): typically a free agent.
    None,
    /// A value FM will not put a number on, e.g. "Not for Sale".
    Unavailable,
    Range {
        low: f64,
        high: f64,
    },
}

/// `text.split(/\s*[-–]\s*/)`.
fn split_dashes(text: &str) -> Vec<&str> {
    let parts: Vec<&str> = text.split(['-', '\u{2013}']).collect();
    let n = parts.len();
    parts
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            let p = if i > 0 { p.trim_start_matches(char::is_whitespace) } else { p };
            if i + 1 < n { p.trim_end_matches(char::is_whitespace) } else { p }
        })
        .collect()
}

pub fn parse_transfer_value(text: Option<&str>) -> TransferValue {
    let Some(text) = text else { return TransferValue::None };
    if crate::util::js_trim(text).is_empty() {
        return TransferValue::None;
    }
    // "€250K - €2.5M" from FM; other exporters may drop the spaces or use an en dash.
    let amounts: Vec<f64> = split_dashes(text).into_iter().filter_map(parse_money).collect();
    if amounts.is_empty() {
        return TransferValue::Unavailable;
    }
    let low = amounts.iter().copied().fold(f64::INFINITY, f64::min);
    let high = amounts.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if high == 0.0 {
        return TransferValue::None;
    }
    TransferValue::Range { low, high }
}

/// A transfer value as one number to sort by: the middle of the range. None when there is no
/// valuation (free agent, "Not for Sale"), so callers can put those last.
pub fn transfer_value_sort_key(text: Option<&str>) -> Option<f64> {
    match parse_transfer_value(text) {
        TransferValue::Range { low, high } => Some((low + high) / 2.0),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Valuation {
    Low,
    #[default]
    Mid,
    High,
}

/// The single figure a value range counts for under the chosen estimate.
pub fn value_estimate(low: f64, high: f64, valuation: Valuation) -> f64 {
    match valuation {
        Valuation::Low => low,
        Valuation::High => high,
        Valuation::Mid => (low + high) / 2.0,
    }
}

/// Wage per week ("€1.9K p/w", "€8K p/m", "€100K p/a"); None when unknown.
pub fn parse_weekly_wage(text: Option<&str>) -> Option<f64> {
    let text = text.filter(|t| !t.is_empty())?;
    let amount = parse_money(text)?;
    let b = text.as_bytes();
    let period = (0..b.len().saturating_sub(2))
        .find(|&i| {
            b[i].eq_ignore_ascii_case(&b'p')
                && b[i + 1] == b'/'
                && matches!(b[i + 2].to_ascii_lowercase(), b'w' | b'm' | b'a')
        })
        .map(|i| b[i + 2].to_ascii_lowercase());
    Some(match period {
        Some(b'm') => (amount * 12.0) / 52.0,
        Some(b'a') => amount / 52.0,
        _ => amount,
    })
}

/// Currency marker in front of an amount ("€", "£", "$"), or None.
pub fn currency_prefix(text: Option<&str>) -> Option<&str> {
    let t = text?.trim_start_matches(char::is_whitespace);
    let end = t
        .char_indices()
        .find(|(_, c)| c.is_ascii_digit() || c.is_whitespace() || matches!(c, '.' | ',' | '-'))
        .map(|(i, _)| i)
        .unwrap_or(t.len());
    if end == 0 {
        return None;
    }
    let after = t[end..].trim_start_matches(char::is_whitespace);
    if after.as_bytes().first().is_some_and(u8::is_ascii_digit) { Some(&t[..end]) } else { None }
}

/// Decimal separator and minus sign `toLocaleString` uses for a BCP 47 tag.
fn locale_number_symbols(locale: &str) -> (char, &'static str) {
    let mut parts = locale.split(['-', '_']);
    let lang = parts.next().unwrap_or("").to_ascii_lowercase();
    let region = parts.next().unwrap_or("").to_ascii_lowercase();
    let comma = match lang.as_str() {
        // Latin American Spanish writes a decimal point.
        "es" => {
            !(region == "419"
                || matches!(region.as_str(), "mx" | "us" | "pr" | "do" | "gt" | "hn" | "ni" | "pa" | "sv" | "pe"))
        }
        "fr" | "de" | "pt" | "it" | "nl" | "da" | "sv" | "nb" | "nn" | "no" | "pl" | "tr" | "el" | "ru" | "id"
        | "fi" | "cs" | "sk" | "hu" | "ro" | "uk" | "bg" | "hr" | "sl" | "sr" | "lt" | "lv" | "et" | "ca" | "is"
        | "vi" => true,
        _ => false,
    };
    let minus = match lang.as_str() {
        "nb" | "nn" | "no" | "sv" | "fi" | "lt" | "sl" | "et" => "\u{2212}",
        "ar" => "\u{200e}-",
        _ => "-",
    };
    (if comma { ',' } else { '.' }, minus)
}

/// An amount the way FM shortens it ("€2.5M", "€750K"). `locale` (a BCP 47 tag) sets the decimal
/// separator for display ("€2,5M" in French); without it the number is written as stored data is.
pub fn format_money(amount: f64, prefix: &str, locale: Option<&str>) -> String {
    let abs = amount.abs();
    let short = |n: f64| -> String {
        let digits = if n.abs() >= 100.0 {
            0
        } else if n.abs() >= 10.0 {
            1
        } else {
            2
        };
        let rounded = js_number(&js_to_fixed(n, digits));
        let s = js_number_string(rounded);
        match locale {
            None => s,
            Some(l) => {
                let (sep, minus) = locale_number_symbols(l);
                let s = if sep == '.' { s } else { s.replace('.', ",") };
                match s.strip_prefix('-') {
                    Some(rest) => format!("{minus}{rest}"),
                    None => s,
                }
            }
        }
    };
    if abs >= 1e9 {
        format!("{prefix}{}B", short(amount / 1e9))
    } else if abs >= 1e6 {
        format!("{prefix}{}M", short(amount / 1e6))
    } else if abs >= 1e3 {
        format!("{prefix}{}K", short(amount / 1e3))
    } else {
        format!("{prefix}{}", short(js_round(amount)))
    }
}

/// A budget typed by the user.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BudgetInput {
    pub value: Option<f64>,
    /// False when there is text that is not an amount.
    pub valid: bool,
}

/// A budget typed by the user ("15M", "750k", "2,500,000"). Blank means no limit.
pub fn parse_budget_input(text: &str) -> BudgetInput {
    let t = crate::util::js_trim(text);
    if t.is_empty() {
        return BudgetInput { value: None, valid: true };
    }
    let value = parse_money(t);
    if value.is_none() || !budget_shape(t) {
        return BudgetInput { value: None, valid: false };
    }
    BudgetInput { value, valid: true }
}

/// `/^[^\d]*\d[\d.,]*\s*[KMB]?\s*$/i`.
fn budget_shape(t: &str) -> bool {
    let Some(start) = t.find(|c: char| c.is_ascii_digit()) else { return false };
    let rest = &t[start + 1..];
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',');
    let rest = rest.trim_start_matches(char::is_whitespace);
    let rest = match rest.as_bytes().first() {
        Some(c) if is_unit(*c) => &rest[1..],
        _ => rest,
    };
    rest.trim_start_matches(char::is_whitespace).is_empty()
}
