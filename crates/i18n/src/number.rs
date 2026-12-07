//! Number formatting per locale, matching `Intl.NumberFormat(<intl tag>, options)` for what the
//! app uses: grouping (with CLDR's minimum grouping digits), decimal separator, fraction digits,
//! percent. Arabic keeps Western digits (`ar-u-nu-latn`).

use super::locales::Locale;

/// Options, like Intl.NumberFormatOptions. Default: 0 to 3 fraction digits, grouped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NumberOptions {
    pub min_fraction: u8,
    pub max_fraction: u8,
    pub grouping: bool,
    pub percent: bool,
}

impl Default for NumberOptions {
    fn default() -> Self {
        NumberOptions { min_fraction: 0, max_fraction: 3, grouping: true, percent: false }
    }
}

impl NumberOptions {
    /// Exactly `digits` fraction digits.
    pub fn fixed(digits: u8) -> Self {
        NumberOptions { min_fraction: digits, max_fraction: digits, ..Self::default() }
    }

    /// Whole numbers.
    pub fn integer() -> Self {
        NumberOptions { max_fraction: 0, ..Self::default() }
    }

    /// A percentage of a 0..1 fraction, no decimals.
    pub fn percent() -> Self {
        NumberOptions { max_fraction: 0, percent: true, ..Self::default() }
    }
}

struct Symbols {
    group: &'static str,
    decimal: &'static str,
    minus: &'static str,
    /// Percent sign and where it goes: `{}` is the number.
    percent_prefix: &'static str,
    percent_suffix: &'static str,
    /// CLDR minimumGroupingDigits: 2 means 4-digit numbers are not grouped (1234, 12.345).
    min_grouping: usize,
}

const NBSP: &str = "\u{a0}";
const NNBSP: &str = "\u{202f}";

fn symbols(locale: Locale) -> Symbols {
    let s = |group, decimal, minus, percent_prefix, percent_suffix, min_grouping| Symbols {
        group,
        decimal,
        minus,
        percent_prefix,
        percent_suffix,
        min_grouping,
    };
    match locale {
        Locale::En | Locale::Es419 | Locale::Ja | Locale::Ko | Locale::Zh => s(",", ".", "-", "", "%", 1),
        Locale::Fr => s(NNBSP, ",", "-", "", "\u{a0}%", 1),
        Locale::De | Locale::Da => s(".", ",", "-", "", "\u{a0}%", 1),
        Locale::Es => s(".", ",", "-", "", "\u{a0}%", 2),
        Locale::Pt => s(NBSP, ",", "-", "", "%", 2),
        Locale::It => s(".", ",", "-", "", "%", 2),
        Locale::Nl | Locale::El | Locale::Id => s(".", ",", "-", "", "%", 1),
        Locale::Sv | Locale::Nb => s(NBSP, ",", "\u{2212}", "", "\u{a0}%", 1),
        Locale::Pl => s(NBSP, ",", "-", "", "%", 2),
        Locale::Tr => s(".", ",", "-", "%", "", 1),
        Locale::Ru => s(NBSP, ",", "-", "", "\u{a0}%", 1),
        Locale::Ar => s(",", ".", "\u{200e}-", "", "\u{200e}%\u{200e}", 1),
    }
}

/// `digits` (a plain decimal string, no sign) rounded half away from zero to `max` fraction
/// digits, as Intl does on the number's shortest decimal form.
fn round_decimal(digits: &str, max: usize) -> (String, String) {
    let (int, frac) = digits.split_once('.').unwrap_or((digits, ""));
    if frac.len() <= max {
        return (int.to_string(), frac.to_string());
    }
    let round_up = frac.as_bytes()[max] >= b'5';
    let mut all: Vec<u8> = int.bytes().chain(frac[..max].bytes()).collect();
    if round_up {
        let mut i = all.len();
        loop {
            if i == 0 {
                all.insert(0, b'1');
                break;
            }
            i -= 1;
            if all[i] == b'9' {
                all[i] = b'0';
            } else {
                all[i] += 1;
                break;
            }
        }
    }
    let split = all.len() - max;
    let s = String::from_utf8(all).unwrap_or_default();
    (s[..split].to_string(), s[split..].to_string())
}

/// The shortest decimal form of a non-negative finite number, never in exponent notation.
fn plain_digits(value: f64) -> String {
    // Rust's `{}` for f64 is the shortest round-trip form without an exponent.
    format!("{value}")
}

/// A plain decimal string times 100 (the decimal point moved two places), for percentages.
fn times_hundred(digits: &str) -> String {
    let (int, frac) = digits.split_once('.').unwrap_or((digits, ""));
    let mut frac = frac.to_string();
    while frac.len() < 2 {
        frac.push('0');
    }
    let (moved, rest) = frac.split_at(2);
    let int = format!("{int}{moved}");
    let int = int.trim_start_matches('0');
    let int = if int.is_empty() { "0" } else { int };
    if rest.is_empty() { int.to_string() } else { format!("{int}.{rest}") }
}

fn group(int: &str, sep: &str, min_grouping: usize) -> String {
    if int.len() < 4 || int.len() < 3 + min_grouping {
        return int.to_string();
    }
    let mut out = String::new();
    let first = int.len() % 3;
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (i + 3 - first).is_multiple_of(3) {
            out.push_str(sep);
        }
        out.push(ch);
    }
    out
}

/// Format `value` for `locale`, like `value.toLocaleString(intlTag, options)`.
pub fn format_number(locale: Locale, value: f64, options: NumberOptions) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    let sym = symbols(locale);
    if value.is_infinite() {
        let sign = if value < 0.0 { sym.minus } else { "" };
        return format!("{sign}∞");
    }
    let mut digits = plain_digits(value.abs());
    if options.percent {
        digits = times_hundred(&digits);
    }
    let max = options.max_fraction.max(options.min_fraction) as usize;
    let (int, mut frac) = round_decimal(&digits, max);
    while frac.len() > options.min_fraction as usize && frac.ends_with('0') {
        frac.pop();
    }
    while frac.len() < options.min_fraction as usize {
        frac.push('0');
    }
    let int = if options.grouping { group(&int, sym.group, sym.min_grouping) } else { int };
    let mut number = int;
    if !frac.is_empty() {
        number.push_str(sym.decimal);
        number.push_str(&frac);
    }
    // Like Intl: a negative number that rounds to zero is "-0".
    let sign = if value.is_sign_negative() { sym.minus } else { "" };
    if options.percent {
        format!("{sign}{}{number}{}", sym.percent_prefix, sym.percent_suffix)
    } else {
        format!("{sign}{number}")
    }
}

/// JavaScript's `String(n)`: "3", "1.5". Used for numbers in plain `{arg}` placeholders.
pub fn js_number_string(value: f64) -> String {
    if value.is_nan() {
        "NaN".to_string()
    } else if value.is_infinite() {
        if value > 0.0 { "Infinity".into() } else { "-Infinity".into() }
    } else if value == 0.0 {
        "0".to_string()
    } else {
        format!("{value}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::locales::LOCALES;

    /// From Node: [1234.5, 12345.678, -5, 50% of 0.5, -50%, 1234567] per Intl tag.
    const EXPECTED: [[&str; 6]; 20] = [
        ["1,234.5", "12,345.678", "-5", "50%", "-50%", "1,234,567"],
        ["1\u{202f}234,5", "12\u{202f}345,678", "-5", "50\u{a0}%", "-50\u{a0}%", "1\u{202f}234\u{202f}567"],
        ["1.234,5", "12.345,678", "-5", "50\u{a0}%", "-50\u{a0}%", "1.234.567"],
        ["1234,5", "12.345,678", "-5", "50\u{a0}%", "-50\u{a0}%", "1.234.567"],
        ["1,234.5", "12,345.678", "-5", "50%", "-50%", "1,234,567"],
        ["1234,5", "12\u{a0}345,678", "-5", "50%", "-50%", "1\u{a0}234\u{a0}567"],
        ["1234,5", "12.345,678", "-5", "50%", "-50%", "1.234.567"],
        ["1.234,5", "12.345,678", "-5", "50%", "-50%", "1.234.567"],
        ["1.234,5", "12.345,678", "-5", "50\u{a0}%", "-50\u{a0}%", "1.234.567"],
        ["1\u{a0}234,5", "12\u{a0}345,678", "\u{2212}5", "50\u{a0}%", "\u{2212}50\u{a0}%", "1\u{a0}234\u{a0}567"],
        ["1\u{a0}234,5", "12\u{a0}345,678", "\u{2212}5", "50\u{a0}%", "\u{2212}50\u{a0}%", "1\u{a0}234\u{a0}567"],
        ["1234,5", "12\u{a0}345,678", "-5", "50%", "-50%", "1\u{a0}234\u{a0}567"],
        ["1.234,5", "12.345,678", "-5", "%50", "-%50", "1.234.567"],
        ["1.234,5", "12.345,678", "-5", "50%", "-50%", "1.234.567"],
        ["1\u{a0}234,5", "12\u{a0}345,678", "-5", "50\u{a0}%", "-50\u{a0}%", "1\u{a0}234\u{a0}567"],
        ["1,234.5", "12,345.678", "\u{200e}-5", "50\u{200e}%\u{200e}", "\u{200e}-50\u{200e}%\u{200e}", "1,234,567"],
        ["1.234,5", "12.345,678", "-5", "50%", "-50%", "1.234.567"],
        ["1,234.5", "12,345.678", "-5", "50%", "-50%", "1,234,567"],
        ["1,234.5", "12,345.678", "-5", "50%", "-50%", "1,234,567"],
        ["1,234.5", "12,345.678", "-5", "50%", "-50%", "1,234,567"],
    ];

    #[test]
    fn matches_intl_number_format() {
        for (locale, want) in LOCALES.iter().zip(EXPECTED) {
            let d = NumberOptions::default();
            let got = [
                format_number(*locale, 1234.5, d),
                format_number(*locale, 12345.678, d),
                format_number(*locale, -5.0, d),
                format_number(*locale, 0.5, NumberOptions::percent()),
                format_number(*locale, -0.5, NumberOptions::percent()),
                format_number(*locale, 1234567.0, d),
            ];
            assert_eq!(got, want.map(String::from), "{locale}");
        }
    }

    #[test]
    fn fraction_digits_and_rounding() {
        let en = Locale::En;
        assert_eq!(format_number(en, 17.5, NumberOptions::fixed(1)), "17.5");
        assert_eq!(format_number(en, 13.0, NumberOptions::fixed(1)), "13.0");
        assert_eq!(format_number(en, 0.125, NumberOptions::fixed(2)), "0.13");
        assert_eq!(format_number(en, 103.7, NumberOptions::fixed(2)), "103.70");
        assert_eq!(format_number(en, 9.995, NumberOptions::fixed(2)), "10.00");
        assert_eq!(format_number(en, 1.23456, NumberOptions::default()), "1.235");
        assert_eq!(format_number(en, 0.07, NumberOptions::percent()), "7%");
        assert_eq!(format_number(en, 35.543, NumberOptions { grouping: false, max_fraction: 1, ..Default::default() }), "35.5");
        assert_eq!(format_number(Locale::De, 26.173, NumberOptions { grouping: false, max_fraction: 1, ..Default::default() }), "26,2");
        assert_eq!(format_number(en, -0.0001, NumberOptions::integer()), "-0");
        assert_eq!(format_number(en, 1.005, NumberOptions { max_fraction: 2, ..Default::default() }), "1.01");
        assert_eq!(js_number_string(3.0), "3");
        assert_eq!(js_number_string(1.5), "1.5");
    }
}
