//! Case- and accent-insensitive name comparison for sorting (port of text.ts).
//!
//! The TypeScript code used `Intl.Collator(undefined, { sensitivity: "base" })`. Here each character
//! gets the weight ICU's root collation gives it at the primary level: accents and case are ignored
//! ("Müller" = "muller", "ø" = "o"), Latin letters such as ə and ı sort as their own letter right after
//! e and i, "æ" reads as "ae", punctuation sorts before digits and digits before letters, katakana
//! equals hiragana, and zero-width characters are ignored. The tables come from ICU (see
//! `text_tables.rs`). ASCII names take a fast path with no allocation.
//!
//! Han characters sort as ICU's root order sorts them: by radical and stroke count, not by code point.
//! The ranks of the Han characters in the Basic Multilingual Plane (U+3400 to U+9FFF and the twelve
//! unified ones among the compatibility ideographs: every character Chinese player names use) come
//! from ICU (`han_ranks.bin`, written by scripts/parity/han-ranks.ts). The rare Han characters of the
//! supplementary planes sort after them, by code point; ICU would interleave them by radical.
//!
//! One difference: `Intl.Collator(undefined)` used the browser's locale, so a Danish browser put "Ø"
//! after "Z" and a Chinese one sorted Han characters by pinyin. This always uses the root order.

use crate::text_tables::{KEEP, LATIN_EXPANSIONS, LATIN_VARIANTS, PUNCT_RANKS};
use std::cmp::Ordering;
use unicode_normalization::char::{decompose_canonical, is_combining_mark};

const WHITESPACE: u32 = 1;
const PUNCT: u32 = 0x100;
const SYMBOL: u32 = 0x1000;
const DIGIT: u32 = 0x2_0000;
const LATIN: u32 = 0x3_0000;
const LETTER: u32 = 0x10_0000;
const HANGUL: u32 = 0x17_0000;
const EAST_ASIAN: u32 = 0x18_0000;
/// Han sorts after every other script (EAST_ASIAN plus any code point stays below this), as in ICU.
const HAN: u32 = 0x30_0000;

const HAN_MAIN: (u32, u32) = (0x3400, 0x9fff);
const HAN_COMPAT: (u32, u32) = (0xfa00, 0xfa2f);
const HAN_SLOTS: usize = (HAN_MAIN.1 - HAN_MAIN.0 + 1 + HAN_COMPAT.1 - HAN_COMPAT.0 + 1) as usize;

/// ICU root ranks of U+3400..=U+9FFF then U+FA00..=U+FA2F, a little-endian u16 each; 0xFFFF where
/// the code point is not a unified ideograph.
static HAN_RANKS: &[u8; 2 * HAN_SLOTS] = include_bytes!("han_ranks.bin");

/// The weight of a Han character, None for anything else.
fn han_key(cp: u32) -> Option<u32> {
    let slot = match cp {
        _ if (HAN_MAIN.0..=HAN_MAIN.1).contains(&cp) => cp - HAN_MAIN.0,
        _ if (HAN_COMPAT.0..=HAN_COMPAT.1).contains(&cp) => HAN_MAIN.1 - HAN_MAIN.0 + 1 + cp - HAN_COMPAT.0,
        // Extensions B to I and the supplementary compatibility ideographs: after the table, by code point.
        0x2_0000..=0x3_ffff => return Some(HAN + 0x1_0000 + cp),
        _ => return None,
    } as usize;
    let rank = u16::from_le_bytes([HAN_RANKS[2 * slot], HAN_RANKS[2 * slot + 1]]);
    (rank != u16::MAX).then_some(HAN + rank as u32)
}

const fn latin(index: u8, rank: u8) -> u32 {
    LATIN + index as u32 * 64 + rank as u32
}

/// Weights of the ASCII characters.
const ASCII_KEYS: [u32; 128] = {
    let mut keys = [0u32; 128];
    let mut b = 0;
    while b < 128 {
        let c = b as u8;
        keys[b] = if c.is_ascii_alphabetic() {
            latin(c.to_ascii_lowercase() - b'a', 0)
        } else if c.is_ascii_digit() {
            DIGIT + (c - b'0') as u32
        } else if c == b' ' || (c >= 9 && c <= 13) {
            WHITESPACE
        } else if c < 32 || c == 127 {
            0
        } else {
            // Punctuation: looked up in PUNCT_RANKS (sorted by char, ASCII first).
            let mut i = 0;
            let mut key = SYMBOL + c as u32;
            while i < PUNCT_RANKS.len() {
                if PUNCT_RANKS[i].0 as u32 == c as u32 {
                    key = PUNCT + PUNCT_RANKS[i].1 as u32;
                    break;
                }
                i += 1;
            }
            key
        };
        b += 1;
    }
    keys
};

/// Compare two names ignoring case and accents. Names equal by that measure compare `Equal`, so a
/// stable sort keeps their order.
pub fn compare_names(a: &str, b: &str) -> Ordering {
    if a.is_ascii() && b.is_ascii() {
        return compare_ascii(a.as_bytes(), b.as_bytes());
    }
    Keys::new(a).cmp(Keys::new(b))
}

#[inline]
fn compare_ascii(a: &[u8], b: &[u8]) -> Ordering {
    let mut ia = a.iter().map(|&c| ASCII_KEYS[c as usize]).filter(|&k| k != 0);
    let mut ib = b.iter().map(|&c| ASCII_KEYS[c as usize]).filter(|&k| k != 0);
    loop {
        match (ia.next(), ib.next()) {
            (Some(x), Some(y)) if x == y => continue,
            (Some(x), Some(y)) => return x.cmp(&y),
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
        }
    }
}

/// The primary weights of a string, lazily.
struct Keys<'a> {
    chars: std::str::Chars<'a>,
    buf: [u32; 8],
    len: u8,
    pos: u8,
}

impl<'a> Keys<'a> {
    fn new(s: &'a str) -> Self {
        Keys { chars: s.chars(), buf: [0; 8], len: 0, pos: 0 }
    }

    fn push(&mut self, k: u32) {
        if k != 0 && (self.len as usize) < self.buf.len() {
            self.buf[self.len as usize] = k;
            self.len += 1;
        }
    }

    /// Weights of one character, into the buffer.
    fn fill(&mut self, c: char) {
        if c.is_ascii() {
            self.push(ASCII_KEYS[c as usize]);
            return;
        }
        if self.table(c) {
            return;
        }
        if KEEP.binary_search(&c).is_ok() {
            for l in c.to_lowercase() {
                self.push(letter_key(l));
            }
            return;
        }
        let mut parts = [char::default(); 8];
        let mut n = 0;
        decompose_canonical(c, |d| {
            if n < parts.len() {
                parts[n] = d;
                n += 1;
            }
        });
        for &d in &parts[..n] {
            if d.is_ascii() {
                self.push(ASCII_KEYS[d as usize]);
            } else if is_combining_mark(d) || is_ignorable(d) {
                continue;
            } else if !self.table(d) {
                for l in d.to_lowercase() {
                    self.push(letter_key(l));
                }
            }
        }
    }

    /// The ICU tables: Latin variants and expansions, punctuation. True when `c` was found.
    fn table(&mut self, c: char) -> bool {
        if let Ok(i) = LATIN_VARIANTS.binary_search_by(|e| e.0.cmp(&c)) {
            let (_, index, rank) = LATIN_VARIANTS[i];
            self.push(latin(index, rank));
            return true;
        }
        if let Ok(i) = LATIN_EXPANSIONS.binary_search_by(|e| e.0.cmp(&c)) {
            for b in LATIN_EXPANSIONS[i].1.bytes() {
                self.push(ASCII_KEYS[b as usize]);
            }
            return true;
        }
        if let Ok(i) = PUNCT_RANKS.binary_search_by(|e| e.0.cmp(&c)) {
            self.push(PUNCT + PUNCT_RANKS[i].1 as u32);
            return true;
        }
        false
    }
}

impl Iterator for Keys<'_> {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        while self.pos >= self.len {
            self.pos = 0;
            self.len = 0;
            let c = self.chars.next()?;
            self.fill(c);
        }
        let k = self.buf[self.pos as usize];
        self.pos += 1;
        Some(k)
    }
}

/// Format characters (zero-width space, joiners, marks of direction) carry no weight.
fn is_ignorable(c: char) -> bool {
    use unicode_general_category::{GeneralCategory, get_general_category};
    matches!(get_general_category(c), GeneralCategory::Format | GeneralCategory::Control)
}

/// The weight of a (lower-case, decomposed) character that is not in the tables.
fn letter_key(c: char) -> u32 {
    let cp = c as u32;
    if c.is_whitespace() {
        return WHITESPACE;
    }
    if is_ignorable(c) {
        return 0;
    }
    if let Some(d) = c.to_digit(10) {
        return DIGIT + d;
    }
    if !crate::util::is_letter(c) && !c.is_numeric() {
        return SYMBOL + (cp & 0xffff);
    }
    match cp {
        // Greek final sigma is sigma.
        0x3c2 => LETTER + 0x3c3,
        // Katakana sorts as hiragana.
        0x30a1..=0x30f6 => EAST_ASIAN + cp - 0x60,
        // Hangul sorts before kana and Han.
        0x1100..=0x11ff | 0x3130..=0x318f | 0xac00..=0xd7af => HANGUL + (cp & 0xffff),
        0..=0x2e7f => LETTER + cp,
        _ => han_key(cp).unwrap_or(EAST_ASIAN + cp),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_case_and_accents() {
        assert_eq!(compare_names("Müller", "muller"), Ordering::Equal);
        assert_eq!(compare_names("Ødegaard", "odegaard"), Ordering::Equal);
        assert_eq!(compare_names("Éder", "Eder"), Ordering::Equal);
        assert_eq!(compare_names("abc", "ABD"), Ordering::Less);
        assert_eq!(compare_names("Zé", "Ab"), Ordering::Greater);
        assert_eq!(compare_names("Strauß", "Strauss"), Ordering::Equal);
        assert_eq!(compare_names("Ann", "Anna"), Ordering::Less);
        // ə sorts as its own letter after e, ı after i.
        assert_eq!(compare_names("Əziz", "Feliu"), Ordering::Less);
        assert_eq!(compare_names("Əziz", "Ezra"), Ordering::Greater);
        assert_eq!(compare_names("Fırat", "Fiz"), Ordering::Greater);
        // Punctuation before digits before letters.
        assert_eq!(compare_names("a_b", "a1"), Ordering::Less);
        assert_eq!(compare_names("a b", "a-b"), Ordering::Less);
    }

    #[test]
    fn han_in_radical_stroke_order() {
        // ICU root order (Intl.Collator("en")): by radical, then stroke count; not by code point.
        let mut names = vec!["黄", "陈", "赵", "王", "杨", "李", "张", "周", "吴", "刘", "丂", "一", "㐀"];
        names.sort_by(|a, b| compare_names(a, b));
        assert_eq!(names, ["一", "丂", "㐀", "刘", "吴", "周", "张", "李", "杨", "王", "赵", "陈", "黄"]);
        // Hangul and kana before Han.
        assert_eq!(compare_names("가", "一"), Ordering::Less);
        assert_eq!(compare_names("あ", "一"), Ordering::Less);
        // A compatibility ideograph equals its unified one.
        assert_eq!(compare_names("\u{f900}", "\u{8c48}"), Ordering::Equal);
    }
}
