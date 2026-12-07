//! CLDR cardinal plural rules for the 20 locales (what Intl.PluralRules gives for each locale's
//! Intl tag: Portuguese is European Portuguese, as FM ships it).

use super::locales::Locale;

/// CLDR plural operands of a number, from its shortest decimal form (as JavaScript writes it).
#[derive(Debug, Clone, Copy)]
struct Operands {
    /// Absolute value.
    n: f64,
    /// Integer digits.
    i: u64,
    /// Number of visible fraction digits.
    v: u32,
    /// Visible fraction digits without trailing zeros, as an integer.
    t: u64,
}

fn operands(value: f64) -> Operands {
    let n = value.abs();
    let s = format!("{n}");
    let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
    let trimmed = frac.trim_end_matches('0');
    Operands {
        n,
        i: int.parse().unwrap_or(u64::MAX),
        v: frac.len() as u32,
        t: trimmed.parse().unwrap_or(0),
    }
}

/// `n` is a whole number in `lo..=hi` (CLDR ranges only match integers).
fn n_in(n: f64, lo: u64, hi: u64) -> bool {
    n.fract() == 0.0 && n >= lo as f64 && n <= hi as f64
}

/// Spanish, French, Italian and Portuguese "many": a multiple of a million (1000000 -> "many").
fn million(o: Operands) -> bool {
    o.v == 0 && o.i != 0 && o.i.is_multiple_of(1_000_000)
}

/// The plural category ("zero", "one", "two", "few", "many" or "other") of `value` in `locale`.
pub fn plural_category(locale: Locale, value: f64) -> &'static str {
    let o = operands(value);
    match locale {
        Locale::En | Locale::De | Locale::Nl | Locale::Sv => {
            if o.i == 1 && o.v == 0 {
                "one"
            } else {
                "other"
            }
        }
        Locale::It | Locale::Pt => {
            if o.i == 1 && o.v == 0 {
                "one"
            } else if million(o) {
                "many"
            } else {
                "other"
            }
        }
        Locale::Es | Locale::Es419 => {
            if o.n == 1.0 {
                "one"
            } else if million(o) {
                "many"
            } else {
                "other"
            }
        }
        Locale::Fr => {
            if o.i <= 1 {
                "one"
            } else if million(o) {
                "many"
            } else {
                "other"
            }
        }
        Locale::Da => {
            if o.n == 1.0 || (o.t != 0 && o.i <= 1) {
                "one"
            } else {
                "other"
            }
        }
        Locale::Nb | Locale::Tr | Locale::El => {
            if o.n == 1.0 {
                "one"
            } else {
                "other"
            }
        }
        Locale::Pl => {
            let (i10, i100) = (o.i % 10, o.i % 100);
            if o.i == 1 && o.v == 0 {
                "one"
            } else if o.v == 0 && (2..=4).contains(&i10) && !(12..=14).contains(&i100) {
                "few"
            } else if o.v == 0
                && ((o.i != 1 && i10 <= 1) || (5..=9).contains(&i10) || (12..=14).contains(&i100))
            {
                "many"
            } else {
                "other"
            }
        }
        Locale::Ru => {
            let (i10, i100) = (o.i % 10, o.i % 100);
            if o.v == 0 && i10 == 1 && i100 != 11 {
                "one"
            } else if o.v == 0 && (2..=4).contains(&i10) && !(12..=14).contains(&i100) {
                "few"
            } else if o.v == 0 && (i10 == 0 || (5..=9).contains(&i10) || (11..=14).contains(&i100)) {
                "many"
            } else {
                "other"
            }
        }
        Locale::Ar => {
            let n100 = if o.n.fract() == 0.0 { o.n % 100.0 } else { -1.0 };
            if o.n == 0.0 {
                "zero"
            } else if o.n == 1.0 {
                "one"
            } else if o.n == 2.0 {
                "two"
            } else if n_in(n100, 3, 10) {
                "few"
            } else if n_in(n100, 11, 99) {
                "many"
            } else {
                "other"
            }
        }
        Locale::Id | Locale::Ja | Locale::Ko | Locale::Zh => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::locales::LOCALES;

    /// Expected categories, from Node's Intl.PluralRules(<intl tag>) for
    /// [0, 1, 2, 3, 5, 11, 12, 21, 22, 25, 101, 111, 1000000, 1.5, 0.5].
    const EXPECTED: &[(&str, [&str; 15])] = &[
        ("en", ["other", "one", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other"]),
        ("fr", ["one", "one", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "many", "one", "one"]),
        ("de", ["other", "one", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other"]),
        ("es", ["other", "one", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "many", "other", "other"]),
        ("es-419", ["other", "one", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "many", "other", "other"]),
        ("pt", ["other", "one", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "many", "other", "other"]),
        ("it", ["other", "one", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "many", "other", "other"]),
        ("nl", ["other", "one", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other"]),
        ("da", ["other", "one", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "one", "one"]),
        ("sv", ["other", "one", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other"]),
        ("nb", ["other", "one", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other"]),
        ("pl", ["many", "one", "few", "few", "many", "many", "many", "many", "few", "many", "many", "many", "many", "other", "other"]),
        ("tr", ["other", "one", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other"]),
        ("el", ["other", "one", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other", "other"]),
        ("ru", ["many", "one", "few", "few", "many", "many", "many", "one", "few", "many", "one", "many", "many", "other", "other"]),
        ("ar", ["zero", "one", "two", "few", "few", "many", "many", "many", "many", "many", "other", "many", "other", "other", "other"]),
        ("id", ["other"; 15]),
        ("ja", ["other"; 15]),
        ("ko", ["other"; 15]),
        ("zh", ["other"; 15]),
    ];

    const VALUES: [f64; 15] = [0.0, 1.0, 2.0, 3.0, 5.0, 11.0, 12.0, 21.0, 22.0, 25.0, 101.0, 111.0, 1_000_000.0, 1.5, 0.5];

    #[test]
    fn matches_intl_plural_rules() {
        assert_eq!(EXPECTED.len(), LOCALES.len());
        for (code, expected) in EXPECTED {
            let locale = Locale::from_code(code).unwrap();
            for (value, want) in VALUES.iter().zip(expected) {
                assert_eq!(plural_category(locale, *value), *want, "{code} {value}");
            }
        }
    }
}
