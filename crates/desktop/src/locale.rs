//! The app's language, as the Electron app picks it: the `language` setting (settings.json), else
//! Windows' languages, else English.

use scoutreporter_i18n::Locale;
use scoutreporter_i18n::locales::resolve_locale;

/// Windows' preferred languages, as an Accept-Language list ("da-DK,en-US").
pub fn system_languages() -> String {
    sys_locale::get_locales().collect::<Vec<_>>().join(",")
}

/// The language for `setting` (a locale code, or None to follow Windows).
pub fn resolve(setting: Option<&str>, system: &str) -> Locale {
    resolve_locale(setting, (!system.is_empty()).then_some(system))
}

/// The language tag the text engine uses to pick fonts for Han characters.
pub fn font_language(locale: Locale) -> &'static str {
    match locale {
        Locale::Ja => "ja",
        Locale::Ko => "ko",
        Locale::Zh => "zh-CN",
        other => other.code(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_wins_then_windows_then_english() {
        assert_eq!(resolve(Some("fr"), "de-DE"), Locale::Fr);
        assert_eq!(resolve(None, "de-DE,en-US"), Locale::De);
        assert_eq!(resolve(Some("xx"), "es-MX"), Locale::Es419);
        assert_eq!(resolve(None, ""), Locale::En);
        assert_eq!(font_language(Locale::Ja), "ja");
    }
}
