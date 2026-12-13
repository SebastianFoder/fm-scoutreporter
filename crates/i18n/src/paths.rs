//! Language in the website's URLs (port of packages/ui/i18n/paths.ts): English (the default) has
//! no prefix, every other language does (/players, /da/players, /ko/players). The desktop app's
//! URLs never carry the language.

use super::locales::{DEFAULT_LOCALE, LOCALES, Locale};

/// The URL prefix for `locale`: "" for English, "/da" for Danish.
pub fn locale_prefix(locale: Locale) -> String {
    if locale == DEFAULT_LOCALE { String::new() } else { format!("/{}", locale.code()) }
}

/// A site path in `locale`: "/players" -> "/da/players", "/" -> "/da". Anything that is not a
/// site path (external URLs, "#anchors", "?query", protocol-relative "//host") is returned as is.
pub fn localize_path(path: &str, locale: Locale) -> String {
    if !path.starts_with('/') || path.starts_with("//") {
        return path.to_string();
    }
    let prefix = locale_prefix(locale);
    if prefix.is_empty() {
        return path.to_string();
    }
    // "/" alone, or "/?q" / "/#a": the prefix replaces the root slash.
    if path == "/" || path.starts_with("/?") || path.starts_with("/#") {
        return format!("{prefix}{}", &path[1..]);
    }
    format!("{prefix}{path}")
}

/// A URL path split into its language prefix and the path without it:
/// "/da/players" -> (Some(Da), "/players"), "/players" -> (None, "/players").
/// "/en/..." is reported as English so callers can send it to the unprefixed URL.
pub fn split_locale(pathname: &str) -> (Option<Locale>, String) {
    if let Some(rest) = pathname.strip_prefix('/') {
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (first, tail) = rest.split_at(end);
        if !first.is_empty()
            && let Some(locale) = Locale::from_code(first) {
                let path = if tail.is_empty() {
                    "/".to_string()
                } else if tail.starts_with('/') {
                    tail.to_string()
                } else {
                    format!("/{tail}")
                };
                return (Some(locale), path);
            }
    }
    (None, pathname.to_string())
}

/// The path without its language prefix: "/da/players" -> "/players".
pub fn strip_locale(pathname: &str) -> String {
    split_locale(pathname).1
}

/// Every language's URL for one page, for hreflang alternates, in LOCALES order.
pub fn localized_paths(path: &str) -> Vec<(Locale, String)> {
    LOCALES.iter().map(|&l| (l, localize_path(path, l))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_has_no_prefix() {
        assert_eq!(locale_prefix(Locale::En), "");
        assert_eq!(locale_prefix(Locale::Da), "/da");
    }

    #[test]
    fn site_paths_get_the_language() {
        assert_eq!(localize_path("/players", Locale::Da), "/da/players");
        assert_eq!(localize_path("/", Locale::Da), "/da");
        assert_eq!(localize_path("/?ids=1", Locale::Ko), "/ko?ids=1");
        assert_eq!(localize_path("/#modes", Locale::Fr), "/fr#modes");
        assert_eq!(localize_path("/players/compare?ids=1,2", Locale::De), "/de/players/compare?ids=1,2");
        assert_eq!(localize_path("/players", Locale::En), "/players");
        assert_eq!(localize_path("https://github.com", Locale::Da), "https://github.com");
        assert_eq!(localize_path("//cdn.example.com/x", Locale::Da), "//cdn.example.com/x");
        assert_eq!(localize_path("#top", Locale::Da), "#top");
        assert_eq!(localize_path("/SCOUT REPORTER Standard.fmf", Locale::En), "/SCOUT REPORTER Standard.fmf");
    }

    #[test]
    fn the_prefix_is_split_off() {
        assert_eq!(split_locale("/da/players"), (Some(Locale::Da), "/players".into()));
        assert_eq!(split_locale("/da"), (Some(Locale::Da), "/".into()));
        assert_eq!(split_locale("/en/faq"), (Some(Locale::En), "/faq".into()));
        assert_eq!(split_locale("/players"), (None, "/players".into()));
        assert_eq!(split_locale("/"), (None, "/".into()));
        assert_eq!(split_locale("/download"), (None, "/download".into()));
        assert_eq!(split_locale("/danish"), (None, "/danish".into()));
        assert_eq!(strip_locale("/ko/staff/backroom"), "/staff/backroom");
        assert_eq!(split_locale("/da?x=1"), (Some(Locale::Da), "/?x=1".into()));
    }

    #[test]
    fn every_languages_url() {
        let paths = localized_paths("/faq");
        let get = |l: Locale| paths.iter().find(|(x, _)| *x == l).unwrap().1.clone();
        assert_eq!(get(Locale::En), "/faq");
        assert_eq!(get(Locale::Nb), "/nb/faq");
        assert_eq!(get(Locale::Zh), "/zh/faq");
        assert_eq!(get(Locale::Es419), "/es-419/faq");
        assert_eq!(paths.len(), 20);
    }

    #[test]
    fn region_codes() {
        assert_eq!(localize_path("/players", Locale::Es419), "/es-419/players");
        assert_eq!(strip_locale("/es-419/players"), "/players");
        assert_eq!(strip_locale("/es/players"), "/players");
    }
}
