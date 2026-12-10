//! The app's copy in the user's language, from the message files the website uses
//! (packages/ui/i18n/messages, embedded by `scoutreporter-i18n`).
//!
//! [`Tr`] is cheap to clone (an `Arc`). Keys are full paths, as in next-intl:
//! `tr.t("desktop.home.title")`, `tr.f("desktop.counts.players", &[("count", 3.into())])`. Rich
//! messages (`<b>`, `<link>`) come as [`Part`]s; `widgets::rich` turns them into text spans.
//! Numbers, dates, sizes and lists are formatted here too, for the language.

use std::sync::Arc;

use scoutreporter_i18n::number::format_number;
use scoutreporter_i18n::{Arg, Catalog, Locale, NumberOptions, Part};

#[derive(Clone)]
pub struct Tr {
    catalog: Arc<Catalog>,
}

impl std::fmt::Debug for Tr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Tr({})", self.locale().code())
    }
}

impl Tr {
    pub fn new(locale: Locale) -> Tr {
        Tr { catalog: Arc::new(Catalog::embedded(locale)) }
    }

    pub fn locale(&self) -> Locale {
        self.catalog.locale()
    }

    pub fn is_rtl(&self) -> bool {
        self.locale().is_rtl()
    }

    /// A message without arguments.
    pub fn t(&self, key: &str) -> String {
        self.catalog.format(key, &[])
    }

    /// A message with arguments (plain text; tags dropped, their text kept).
    pub fn f(&self, key: &str, args: &[(&str, Arg)]) -> String {
        self.catalog.format(key, args)
    }

    /// A message with tags, as parts.
    pub fn parts(&self, key: &str, args: &[(&str, Arg)]) -> Vec<Part> {
        self.catalog.parts(key, args)
    }

    pub fn has(&self, key: &str) -> bool {
        self.catalog.has(key)
    }

    /// A whole number, grouped for the language ("40,000", "40.000").
    pub fn int(&self, n: impl Into<f64>) -> String {
        format_number(self.locale(), n.into(), NumberOptions::integer())
    }

    /// A number with exactly `digits` decimals.
    pub fn fixed(&self, n: f64, digits: u8) -> String {
        format_number(self.locale(), n, NumberOptions::fixed(digits))
    }

    /// "+3", "-2", "0" (Intl's signDisplay: "exceptZero").
    pub fn signed(&self, n: i64) -> String {
        let abs = self.int(n.unsigned_abs() as f64);
        match n.signum() {
            1 => format!("+{abs}"),
            -1 => format!("-{abs}"),
            _ => abs,
        }
    }

    /// A date ("14 August 2027") from an ISO date or date-time.
    pub fn date(&self, iso: &str) -> String {
        match scoutreporter_i18n::date::parse_iso_date(iso) {
            Some((y, m, d)) => scoutreporter_i18n::date::format_long_date(self.locale(), y, m, d),
            None => iso.to_string(),
        }
    }

    /// A moment as date and local time ("14 August 2027, 21:40").
    pub fn date_time(&self, iso: &str) -> String {
        use chrono::{DateTime, Local};
        match DateTime::parse_from_rfc3339(iso) {
            Ok(t) => {
                let local = t.with_timezone(&Local);
                let date = local.format("%Y-%m-%d").to_string();
                format!("{}, {}", self.date(&date), local.format("%H:%M"))
            }
            Err(_) => self.date(iso),
        }
    }

    /// A date with a short month ("7 Dec 2026"), as the website's scan labels.
    pub fn date_short(&self, iso: &str) -> String {
        match scoutreporter_i18n::date::parse_iso_date(iso) {
            Some((y, m, d)) => scoutreporter_i18n::date::format_short_date(self.locale(), y, m, d),
            None => iso.to_string(),
        }
    }

    /// A moment in local time as the website's `dateStyle: "medium", timeStyle: "short"` ("7 Dec
    /// 2026, 16:19"; "scanned ..." on the Scans page).
    pub fn date_time_medium(&self, iso: &str) -> String {
        use chrono::{DateTime, Datelike, Local, Timelike};
        match DateTime::parse_from_rfc3339(iso) {
            Ok(t) => {
                let l = t.with_timezone(&Local);
                scoutreporter_i18n::date::format_medium_date_time(self.locale(), l.year(), l.month(), l.day(), l.hour(), l.minute())
            }
            Err(_) => self.date_short(iso),
        }
    }

    /// A moment as day, short month and local time, no year ("7 Dec, 16:19"; the source bar's
    /// "Scanned").
    pub fn short_date_time(&self, iso: &str) -> String {
        use chrono::{DateTime, Datelike, Local, Timelike};
        match DateTime::parse_from_rfc3339(iso) {
            Ok(t) => {
                let l = t.with_timezone(&Local);
                scoutreporter_i18n::date::format_short_date_time(self.locale(), l.month(), l.day(), l.hour(), l.minute())
            }
            Err(_) => self.date(iso),
        }
    }

    /// "1.4 GB" or "140 MB".
    pub fn bytes(&self, bytes: u64) -> String {
        if bytes >= 1_000_000_000 {
            format!("{} GB", format_number(self.locale(), bytes as f64 / 1e9, NumberOptions::fixed(1)))
        } else {
            format!("{} MB", self.int((bytes as f64 / 1e6).round().max(1.0)))
        }
    }

    /// "a, b and c" (Intl.ListFormat, conjunction).
    pub fn list(&self, items: &[String]) -> String {
        let and = match self.locale() {
            Locale::En => " and ",
            Locale::Fr => " et ",
            Locale::De => " und ",
            Locale::Es | Locale::Es419 => " y ",
            Locale::Pt | Locale::It => " e ",
            Locale::Nl => " en ",
            Locale::Da | Locale::Nb => " og ",
            Locale::Sv => " och ",
            Locale::Pl => " i ",
            Locale::Tr => " ve ",
            Locale::El => " και ",
            Locale::Ru => " и ",
            Locale::Ar => " و",
            Locale::Id => " dan ",
            Locale::Ja => "、",
            Locale::Ko => " 및 ",
            Locale::Zh => "和",
        };
        let comma = match self.locale() {
            Locale::Ja | Locale::Zh => "、",
            Locale::Ar => "، ",
            _ => ", ",
        };
        match items {
            [] => String::new(),
            [one] => one.clone(),
            [rest @ .., last] => format!("{}{and}{last}", rest.join(comma)),
        }
    }

    /// An attribute's name ("Off The Ball") in the language.
    pub fn attribute(&self, key: scoutreporter_core::AttributeKey) -> String {
        let id = format!("fm.attributes.{}", key.as_str());
        if self.has(&id) { self.t(&id) } else { key.label() }
    }
}

/// `n` as a message argument.
pub fn num(n: impl Into<f64>) -> Arg {
    Arg::Num(n.into())
}

/// `s` as a message argument.
pub fn s(s: impl Into<String>) -> Arg {
    Arg::from(s.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_numbers_and_lists() {
        let tr = Tr::new(Locale::En);
        assert_eq!(tr.t("desktop.home.title"), "Scan Football Manager");
        assert_eq!(tr.f("desktop.counts.players", &[("count", num(3))]), "3 players");
        assert_eq!(tr.int(40000), "40,000");
        assert_eq!(tr.signed(3), "+3");
        assert_eq!(tr.signed(-2), "-2");
        assert_eq!(tr.signed(0), "0");
        assert_eq!(tr.bytes(145_000_000), "145 MB");
        assert_eq!(tr.bytes(1_400_000_000), "1.4 GB");
        assert_eq!(tr.list(&["a".into(), "b".into()]), "a and b");
        assert_eq!(tr.date("2027-08-14"), "14 August 2027");
        let da = Tr::new(Locale::Da);
        assert_eq!(da.int(40000), "40.000");
        assert!(Tr::new(Locale::Ar).is_rtl());
        assert_ne!(Tr::new(Locale::Ja).t("desktop.home.title"), "Scan Football Manager");
    }

    /// Every message key written out in the app's source exists in the English messages (keys
    /// built at run time are checked below).
    #[test]
    fn every_key_in_the_source_exists() {
        let en = Tr::new(Locale::En);
        let prefixes = ["desktop.", "chrome.", "fm.", "settings.", "staff.", "players.", "squad.", "bestXi.", "common."];
        let mut dirs = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
        let mut missing = Vec::new();
        while let Some(path) = dirs.pop() {
            if path.is_dir() {
                dirs.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for literal in text.split('"').skip(1).step_by(2) {
                let is_key = prefixes.iter().any(|p| literal.starts_with(p))
                    && literal.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
                    && !literal.ends_with('.')
                    && !literal.ends_with(".json");
                if is_key && !en.has(literal) {
                    missing.push(format!("{}: {literal}", path.display()));
                }
            }
        }
        assert!(missing.is_empty(), "missing message keys: {missing:#?}");
        for code in ["not-running", "no-access", "not-loaded", "nothing-found", "too-much-unread", "no-search", "no-club", "busy", "missing-reader", "x"] {
            assert!(en.has(&format!("desktop.home.errors.{}", crate::screens::scans::error_key(code))));
        }
        for d in ["men", "women", "both"] {
            assert!(en.has(&format!("desktop.settings.databases.{d}")));
        }
    }
}
