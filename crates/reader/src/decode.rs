//! Pure decoding of FM's raw values: no memory access, so these are unit-tested without the game.
//! Rules adapted from FMSuperScout (MIT).

use crate::date::Date;
use crate::fields::JOB_PREF_GROUPS;

/// Attributes are stored x5 (0..100); FM shows them rounded to 1..20.
pub fn attribute(raw: u8) -> i32 {
    let v = (raw as f64 / 5.0 + 0.5).floor() as i32;
    v.clamp(0, 20)
}

/// Personality and a few staff values are stored as raw 1..20; anything else is unknown (0).
pub fn raw20(raw: i32) -> i32 {
    if (1..=20).contains(&raw) { raw } else { 0 }
}

/// FM date: u32, year = raw >> 16, day of year = raw & 0x1ff. (0, 0) when implausible.
pub fn fm_date(raw: u32) -> (i32, i32) {
    let year = (raw >> 16) as i32;
    let doy = (raw & 0x1ff) as i32;
    if !(1900..=2100).contains(&year) || !(1..=366).contains(&doy) {
        return (0, 0);
    }
    (year, doy)
}

/// ISO date (yyyy-MM-dd) of an FM date, or None for a missing or sentinel date.
pub fn fm_date_iso(raw: u32, min_year: i32) -> Option<String> {
    let (year, doy) = fm_date(raw);
    if year == 0 || year < min_year {
        return None;
    }
    // Day 366 in a non-leap year would roll over into the next year.
    if doy > if Date::is_leap(year) { 366 } else { 365 } {
        return None;
    }
    Some(Date::from_ordinal(year, doy).iso())
}

/// Age on `now` of someone born on day `doy` of `year`; 0 when unknown.
pub fn age_at(year: i32, doy: i32, now: Date) -> i32 {
    if year == 0 {
        return 0;
    }
    let age = now.year - year - if doy <= now.day_of_year() { 0 } else { 1 };
    if (0..=80).contains(&age) { age } else { 0 }
}

/// FM's "not set" sentinel 0xFFFFFFFF means unknown (-1).
pub fn money(v: u32) -> i64 {
    if v == 0xFFFF_FFFF { -1 } else { v as i64 }
}

/// The value field also uses 300,000,000 as "not set".
pub fn money_value(v: u32) -> i64 {
    if v == 0xFFFF_FFFF || v == 300_000_000 { -1 } else { v as i64 }
}

/// Only real club, competition and nation names: mostly Latin letters, no stray bytes. Accepts the
/// whole Latin Unicode range (Extended-A/B and Additional), so Polish and Turkish names pass.
/// Counted in UTF-16 units, as the C# reader did.
pub fn plausible_name(s: Option<&str>) -> bool {
    let Some(s) = s else { return false };
    let len = s.encode_utf16().count();
    if s.is_empty() || !(2..=48).contains(&len) {
        return false;
    }
    let (mut latin, mut weird) = (0, 0);
    for c in s.chars() {
        let u = c as u32;
        if c.is_ascii_alphabetic() {
            latin += 1;
        } else if u > 0x7F && !(u <= 0xFFFF && c.is_alphabetic() && (u <= 0x24F || (0x1E00..=0x1EFF).contains(&u))) {
            weird += 1;
        }
    }
    latin >= 2 && weird == 0
}

/// The job preference table: 15 scores (1..20), one per job group. Returns the groups with the top
/// score (FM's "Preferred job"; empty when there is no clear preference, below 10, or more than three
/// tie) and all scores (None when the table is missing or unreadable).
pub fn job_preferences(table: Option<&[u8]>) -> (Vec<i32>, Option<[u8; JOB_PREF_GROUPS]>) {
    let mut preferred = Vec::new();
    let Some(table) = table else { return (preferred, None) };
    if table.len() != JOB_PREF_GROUPS {
        return (preferred, None);
    }
    let mut max = 0u8;
    for &v in table {
        if v > 20 {
            return (preferred, None);
        }
        max = max.max(v);
    }
    if max == 0 {
        return (preferred, None);
    }
    let mut scores = [0u8; JOB_PREF_GROUPS];
    scores.copy_from_slice(table);
    if max < 10 {
        return (preferred, Some(scores));
    }
    for (i, &v) in table.iter().enumerate() {
        if v == max {
            preferred.push(i as i32);
        }
    }
    if preferred.len() > 3 {
        preferred.clear();
    }
    (preferred, Some(scores))
}

/// The job byte on the contract (personJobTypes), named in English.
pub fn job_name(id: i32) -> Option<&'static str> {
    Some(match id {
        1 => "Player",
        2 => "Coach",
        3 => "Player/Coach",
        4 => "Chairman",
        6 => "Director",
        8 => "Managing Director",
        10 => "Director of Football",
        12 => "Physio",
        14 => "Scout",
        16 => "Manager",
        17 => "Player/Manager",
        20 => "Assistant Manager",
        21 => "Player/Assistant Manager",
        22 => "Media Analyst",
        24 => "General Manager",
        26 => "Fitness Coach",
        27 => "Player/Fitness Coach",
        34 => "Goalkeeping Coach",
        35 => "Player/Goalkeeping Coach",
        36 => "Head of Data Analysis",
        38 => "Club Doctor",
        40 => "Head of Sports Science",
        42 => "Data Analyst",
        44 => "Chief Scout",
        45 => "Player/Chief Scout",
        46 => "Doctor",
        48 => "Sports Scientist",
        49 => "Player/Youth Coach",
        50 => "Head Physio",
        52 => "Under-19 Manager",
        54 => "First-Team Coach",
        64 => "Head of Youth Development",
        65 => "Player/Head of Youth Development",
        66 => "Owner",
        70 => "President",
        86 => "Loan Manager",
        88 => "Technical Director",
        144 => "Caretaker Manager",
        // Analyst roles (FM26 and FM27), pinned upstream on 02-11-2026 from attribute profiles.
        58 => "Recruitment Analyst",
        60 => "Performance Analyst",
        62 => "Head of Performance Analysis",
        _ => return None,
    })
}
