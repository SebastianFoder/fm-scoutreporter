//! The languages the site and the desktop app are translated into (port of
//! packages/ui/i18n/locales.ts). On the website the language is in the URL (/da/players, see
//! paths.rs); the `NEXT_LOCALE` cookie and the browser's languages pick which URL an unprefixed
//! visit is sent to. In the desktop app it is the cookie the app sends, else the OS language, else
//! English.

/// One of the 20 languages. `code()` is the URL / message folder code ("es-419").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Locale {
    En,
    Fr,
    De,
    Es,
    Es419,
    Pt,
    It,
    Nl,
    Da,
    Sv,
    Nb,
    Pl,
    Tr,
    El,
    Ru,
    Ar,
    Id,
    Ja,
    Ko,
    Zh,
}

/// Every language, in the order of LOCALES in locales.ts.
pub const LOCALES: [Locale; 20] = [
    Locale::En,
    Locale::Fr,
    Locale::De,
    Locale::Es,
    Locale::Es419,
    Locale::Pt,
    Locale::It,
    Locale::Nl,
    Locale::Da,
    Locale::Sv,
    Locale::Nb,
    Locale::Pl,
    Locale::Tr,
    Locale::El,
    Locale::Ru,
    Locale::Ar,
    Locale::Id,
    Locale::Ja,
    Locale::Ko,
    Locale::Zh,
];

pub const DEFAULT_LOCALE: Locale = Locale::En;

/// next-intl's default cookie name, kept so existing visitors' choice still counts. Holds a code.
pub const LOCALE_COOKIE: &str = "NEXT_LOCALE";

/// Flags drawn by components/flag.rs. A language is not a country: these are the usual picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlagCode {
    Gb,
    Fr,
    De,
    Es,
    Mx,
    Pt,
    It,
    Nl,
    Dk,
    Se,
    No,
    Pl,
    Tr,
    Gr,
    Ru,
    Sa,
    Id,
    Jp,
    Kr,
    Cn,
}

/// A language's name in itself, flag and Intl tag. `short` is the name in the language picker's
/// grid, where the full one doesn't fit. Arabic reads right to left; its numbers stay Western
/// ("nu-latn"), as FM and its exports write them.
#[derive(Clone, Copy, Debug)]
pub struct LocaleInfo {
    pub code: &'static str,
    pub name: &'static str,
    pub short: Option<&'static str>,
    pub flag: FlagCode,
    pub intl: &'static str,
    pub rtl: bool,
}

const fn info(code: &'static str, name: &'static str, flag: FlagCode, intl: &'static str) -> LocaleInfo {
    LocaleInfo { code, name, short: None, flag, intl, rtl: false }
}

impl Locale {
    pub const fn info(self) -> LocaleInfo {
        match self {
            Locale::En => info("en", "English", FlagCode::Gb, "en-GB"),
            Locale::Fr => info("fr", "Français", FlagCode::Fr, "fr-FR"),
            Locale::De => info("de", "Deutsch", FlagCode::De, "de-DE"),
            Locale::Es => info("es", "Español", FlagCode::Es, "es-ES"),
            Locale::Es419 => LocaleInfo {
                code: "es-419",
                name: "Español (Latinoamérica)",
                short: Some("Español (LatAm)"),
                flag: FlagCode::Mx,
                intl: "es-419",
                rtl: false,
            },
            Locale::Pt => info("pt", "Português", FlagCode::Pt, "pt-PT"),
            Locale::It => info("it", "Italiano", FlagCode::It, "it-IT"),
            Locale::Nl => info("nl", "Nederlands", FlagCode::Nl, "nl-NL"),
            Locale::Da => info("da", "Dansk", FlagCode::Dk, "da-DK"),
            Locale::Sv => info("sv", "Svenska", FlagCode::Se, "sv-SE"),
            Locale::Nb => info("nb", "Norsk", FlagCode::No, "nb-NO"),
            Locale::Pl => info("pl", "Polski", FlagCode::Pl, "pl-PL"),
            Locale::Tr => info("tr", "Türkçe", FlagCode::Tr, "tr-TR"),
            Locale::El => info("el", "Ελληνικά", FlagCode::Gr, "el-GR"),
            Locale::Ru => info("ru", "Русский", FlagCode::Ru, "ru-RU"),
            Locale::Ar => LocaleInfo {
                code: "ar",
                name: "العربية",
                short: None,
                flag: FlagCode::Sa,
                intl: "ar-u-nu-latn",
                rtl: true,
            },
            Locale::Id => info("id", "Bahasa Indonesia", FlagCode::Id, "id-ID"),
            Locale::Ja => info("ja", "日本語", FlagCode::Jp, "ja-JP"),
            Locale::Ko => info("ko", "한국어", FlagCode::Kr, "ko-KR"),
            Locale::Zh => info("zh", "简体中文", FlagCode::Cn, "zh-CN"),
        }
    }

    /// The URL and message-folder code: "en", "es-419".
    pub const fn code(self) -> &'static str {
        self.info().code
    }

    /// The language's name in itself.
    pub const fn name(self) -> &'static str {
        self.info().name
    }

    /// The name in the language picker's grid.
    pub const fn short_name(self) -> &'static str {
        match self.info().short {
            Some(s) => s,
            None => self.info().name,
        }
    }

    /// BCP 47 tag for number and date formatting: "en" -> "en-GB".
    pub const fn intl_tag(self) -> &'static str {
        self.info().intl
    }

    /// The page's text direction: "rtl" for Arabic.
    pub const fn dir(self) -> &'static str {
        if self.info().rtl { "rtl" } else { "ltr" }
    }

    pub const fn is_rtl(self) -> bool {
        self.info().rtl
    }

    /// The `<html lang>` value, as the Next.js site set it.
    pub const fn html_lang(self) -> &'static str {
        match self {
            Locale::En => "en-GB",
            Locale::Zh => "zh-CN",
            other => other.code(),
        }
    }

    /// Open Graph locale: "da" -> "da_DK".
    pub fn og_locale(self) -> String {
        self.intl_tag().replacen('-', "_", 1)
    }

    /// The locale for a code ("da", "es-419"), if it is one of ours.
    pub fn from_code(code: &str) -> Option<Locale> {
        LOCALES.iter().copied().find(|l| l.code() == code)
    }
}

impl std::fmt::Display for Locale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

pub fn is_locale(value: &str) -> bool {
    Locale::from_code(value).is_some()
}

/// BCP 47 tag for a code, English's for anything else.
pub fn intl_tag(code: &str) -> &'static str {
    Locale::from_code(code).unwrap_or(DEFAULT_LOCALE).intl_tag()
}

/// The text direction for a code.
pub fn locale_dir(code: &str) -> &'static str {
    Locale::from_code(code).unwrap_or(DEFAULT_LOCALE).dir()
}

/// Language subtags that mean one of our locales. Norwegian: "no" and Nynorsk read Bokmål fine.
fn alias(language: &str) -> &str {
    match language {
        "no" | "nn" => "nb",
        "in" => "id",
        other => other,
    }
}

/// The locale for one language tag: "es-MX" is Latin American Spanish, "es-ES" and plain "es"
/// Spain's. Other regions don't change the language. `tag` is lower case.
fn locale_for_tag(tag: &str) -> Option<Locale> {
    let mut parts = tag.split('-');
    let language = parts.next().unwrap_or("");
    let region = parts.next();
    if language == "es"
        && let Some(region) = region {
            let two_letters = region.len() == 2 && region.chars().all(|c| c.is_ascii_lowercase());
            if (region == "419" || two_letters) && region != "es" {
                return Some(Locale::Es419);
            }
        }
    Locale::from_code(alias(language))
}

/// The best of our locales for an Accept-Language header (or `navigator.languages` joined with
/// commas), else English.
pub fn negotiate_locale(accept_language: Option<&str>) -> Locale {
    let Some(header) = accept_language else { return DEFAULT_LOCALE };
    let mut ranked: Vec<(String, f64, usize)> = header
        .split(',')
        .enumerate()
        .filter_map(|(i, part)| {
            let mut pieces = part.trim().split(';');
            let tag = pieces.next().unwrap_or("").trim().to_lowercase();
            let q = pieces
                .map(str::trim)
                .find_map(|p| p.strip_prefix("q="))
                .map(|q| q.trim().parse::<f64>().unwrap_or(0.0))
                .unwrap_or(1.0);
            (!tag.is_empty() && q > 0.0).then_some((tag, q, i))
        })
        .collect();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then(a.2.cmp(&b.2)));
    ranked.iter().find_map(|(tag, _, _)| locale_for_tag(tag)).unwrap_or(DEFAULT_LOCALE)
}

/// The cookie wins; a missing or unknown value falls back to the browser's languages.
pub fn resolve_locale(cookie: Option<&str>, accept_language: Option<&str>) -> Locale {
    cookie.and_then(Locale::from_code).unwrap_or_else(|| negotiate_locale(accept_language))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negotiate_picks_the_best_supported_language() {
        let n = |s: &str| negotiate_locale(Some(s)).code();
        assert_eq!(n("fr-FR,fr;q=0.9,en;q=0.8"), "fr");
        assert_eq!(n("ko-KR"), "ko");
        assert_eq!(n("zh-CN,zh;q=0.9"), "zh");
        assert_eq!(n("zh-Hans"), "zh");
        assert_eq!(n("nb-NO,no;q=0.9"), "nb");
        assert_eq!(n("nn"), "nb");
        assert_eq!(n("th-TH,de;q=0.5"), "de");
        assert_eq!(n("en;q=0.2,da;q=0.9"), "da");
        assert_eq!(n("ja"), "ja");
        assert_eq!(n("th"), "en");
        assert_eq!(n("es-ES,es;q=0.9"), "es");
        assert_eq!(n("es"), "es");
        assert_eq!(n("es-MX,es;q=0.9"), "es-419");
        assert_eq!(n("es-419"), "es-419");
        assert_eq!(n("pt-BR"), "pt");
        assert_eq!(n("ar-SA"), "ar");
        assert_eq!(n("in-ID"), "id");
        assert_eq!(n(""), "en");
        assert_eq!(negotiate_locale(None).code(), "en");
    }

    #[test]
    fn resolve_cookie_wins_unless_unknown() {
        assert_eq!(resolve_locale(Some("sv"), Some("fr")).code(), "sv");
        assert_eq!(resolve_locale(Some("xx"), Some("fr")).code(), "fr");
        assert_eq!(resolve_locale(None, Some("es-ES")).code(), "es");
    }

    #[test]
    fn info_and_direction() {
        assert_eq!(Locale::Ar.dir(), "rtl");
        assert_eq!(Locale::Da.dir(), "ltr");
        assert_eq!(intl_tag("en"), "en-GB");
        assert_eq!(intl_tag("xx"), "en-GB");
        assert_eq!(Locale::Da.og_locale(), "da_DK");
        assert_eq!(Locale::Ar.og_locale(), "ar_u-nu-latn");
        assert_eq!(Locale::En.html_lang(), "en-GB");
        assert_eq!(Locale::Es419.short_name(), "Español (LatAm)");
        assert_eq!(LOCALES.len(), 20);
    }
}
