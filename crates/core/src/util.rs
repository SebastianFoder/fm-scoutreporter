//! Small helpers that reproduce JavaScript's number and string semantics, so the Rust port gives
//! the same results as the TypeScript code it replaces (rounding, number formatting, trimming).

use std::cmp::Ordering;

/// `Math.round`: halves round towards +infinity (`-2.5` -> `-2`, `2.5` -> `3`).
#[inline]
pub fn js_round(x: f64) -> f64 {
    let r = x.round();
    if r - x == -0.5 { r + 1.0 } else { r }
}

/// A comparator value as JavaScript's `sort` reads it: negative, positive, or 0 (also for NaN).
/// Chain with `.then_with` to mirror `a || b` in a TypeScript comparator.
#[inline]
pub fn js_cmp(diff: f64) -> Ordering {
    if diff < 0.0 {
        Ordering::Less
    } else if diff > 0.0 {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

/// Whitespace as JavaScript's `trim` sees it (Unicode white space plus the BOM).
#[inline]
pub fn is_js_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// `String.prototype.trim`.
#[inline]
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// Length in UTF-16 code units (`string.length`).
#[inline]
pub fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// `\p{L}`: a letter of any script (general category Lu, Ll, Lt, Lm or Lo).
#[inline]
pub fn is_letter(c: char) -> bool {
    use unicode_general_category::{GeneralCategory as G, get_general_category};
    if c.is_ascii() {
        return c.is_ascii_alphabetic();
    }
    matches!(
        get_general_category(c),
        G::UppercaseLetter | G::LowercaseLetter | G::TitlecaseLetter | G::ModifierLetter | G::OtherLetter
    )
}

/// `String(n)` for a number: the shortest round-trip digits, `1e21` style exponents for very large
/// or small values, "NaN" and "Infinity".
pub fn js_number_string(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if n == 0.0 {
        return "0".into();
    }
    let abs = n.abs();
    if (1e-6..1e21).contains(&abs) {
        return format!("{n}");
    }
    // Exponent form: "1.5e+21", "1e-7".
    let s = format!("{n:e}");
    match s.split_once('e') {
        Some((mantissa, exp)) if !exp.starts_with('-') => format!("{mantissa}e+{exp}"),
        _ => s,
    }
}

/// `Number.prototype.toFixed(digits)`: exact decimal rounding, ties away from zero.
pub fn js_to_fixed(x: f64, digits: usize) -> String {
    if !x.is_finite() || x.abs() >= 1e21 {
        return js_number_string(x);
    }
    let x = if x == 0.0 { 0.0 } else { x };
    // Rust rounds exact ties to even; JavaScript picks the larger magnitude. Ties are rare, so look
    // a little further first and only expand the value exactly when it might be one.
    let probe = format!("{:.*}", digits + 40, x.abs());
    let tail = &probe[probe.len() - 40..];
    if tail.starts_with('5') && tail[1..].bytes().all(|b| b == b'0') {
        let exact = format!("{:.*}", digits + 1100, x.abs());
        let (head, rest) = exact.split_at(exact.len() - 1100);
        if rest.starts_with('5') && rest[1..].bytes().all(|b| b == b'0') {
            let head = if digits == 0 { head.trim_end_matches('.') } else { head };
            let up = bump_decimal(head);
            return if x < 0.0 { format!("-{up}") } else { up };
        }
    }
    format!("{:.*}", digits, x)
}

/// "12.34" -> "12.35", "9.99" -> "10.00", "0" -> "1" (a positive decimal string, last digit up).
fn bump_decimal(s: &str) -> String {
    let mut bytes: Vec<u8> = s.bytes().collect();
    let mut i = bytes.len();
    loop {
        if i == 0 {
            bytes.insert(0, b'1');
            break;
        }
        i -= 1;
        match bytes[i] {
            b'.' => continue,
            b'9' => bytes[i] = b'0',
            d => {
                bytes[i] = d + 1;
                break;
            }
        }
    }
    String::from_utf8(bytes).unwrap_or_default()
}

/// `Number(s)` for the strings the parsers pass it (decimal numbers, possibly blank): blank is 0,
/// anything unreadable is NaN.
pub fn js_number(s: &str) -> f64 {
    let t = js_trim(s);
    if t.is_empty() {
        return 0.0;
    }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return u64::from_str_radix(hex, 16).map(|v| v as f64).unwrap_or(f64::NAN);
    }
    // Rust accepts "inf", "nan" and similar words that JavaScript does not.
    if t.bytes().any(|b| b.is_ascii_alphabetic() && b != b'e' && b != b'E') {
        return f64::NAN;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

/// `Number.parseInt(s, 10)`: leading digits after optional white space and sign; NaN when none.
pub fn js_parse_int(s: &str) -> f64 {
    let t = s.trim_start_matches(is_js_space);
    let (neg, rest) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let digits: &str = &rest[..rest.bytes().take_while(u8::is_ascii_digit).count()];
    if digits.is_empty() {
        return f64::NAN;
    }
    let v: f64 = digits.parse().unwrap_or(f64::NAN);
    if neg { -v } else { v }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_like_javascript() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(0.49999999999999994), 0.0);
        assert_eq!(js_round(13.5), 14.0);
    }

    #[test]
    fn to_fixed_like_javascript() {
        assert_eq!(js_to_fixed(13.25, 1), "13.3");
        assert_eq!(js_to_fixed(1.005, 2), "1.00"); // 1.005 is below the tie in binary
        assert_eq!(js_to_fixed(2.5, 0), "3");
        assert_eq!(js_to_fixed(9.95, 1), "9.9"); // 9.95 is below 9.95 in binary
        assert_eq!(js_to_fixed(0.125, 2), "0.13");
        assert_eq!(js_to_fixed(99.5, 0), "100");
        assert_eq!(js_to_fixed(-1.25, 1), "-1.3");
        assert_eq!(js_to_fixed(14.0, 1), "14.0");
    }

    #[test]
    fn number_strings() {
        assert_eq!(js_number_string(14.7), "14.7");
        assert_eq!(js_number_string(120.0), "120");
        assert_eq!(js_number_string(-0.0), "0");
        assert_eq!(js_number_string(1e21), "1e+21");
        assert_eq!(js_number_string(1e-7), "1e-7");
        assert_eq!(js_number(""), 0.0);
        assert!(js_number("abc").is_nan());
        assert_eq!(js_parse_int("12abc"), 12.0);
        assert!(js_parse_int("").is_nan());
    }
}
