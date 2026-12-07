//! Message catalogs: the JSON messages in packages/ui/i18n/messages/<locale>/<ns>.json, flattened
//! to dotted keys ("players.list.title") and formatted with the ICU formatter.
//!
//! What is embedded where:
//! - Native builds (the prerender binary, tests, and the desktop shell if it wants) embed every
//!   locale: size does not matter there. A key missing from a locale falls back to English.
//! - The browser build embeds none. Each locale's messages are one bundle,
//!   `/i18n/<locale>.<hash>.json` (flat JSON with English already filled in under any missing key,
//!   written by the prerender binary from `bundle_json`), which the page preloads alongside the
//!   wasm and the app fetches before it mounts. That keeps the wasm 120 KB (English) to 1.3 MB
//!   (all languages) of JSON smaller, and every language loads the same way.

use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::collections::BTreeSet;
use std::sync::Arc;

use super::format::{Arg, Part, format_parts};
use super::icu;
#[cfg(not(target_arch = "wasm32"))]
use super::locales::DEFAULT_LOCALE;
use super::locales::Locale;
use super::namespaces::NAMESPACES;

/// The 20 namespace files of one locale, embedded at compile time (native builds).
#[cfg(not(target_arch = "wasm32"))]
macro_rules! namespace_files {
    ($locale:literal) => {
        [
            namespace_files!(@one $locale, "common"),
            namespace_files!(@one $locale, "chrome"),
            namespace_files!(@one $locale, "fm"),
            namespace_files!(@one $locale, "settings"),
            namespace_files!(@one $locale, "importer"),
            namespace_files!(@one $locale, "players"),
            namespace_files!(@one $locale, "scouting"),
            namespace_files!(@one $locale, "bestXi"),
            namespace_files!(@one $locale, "squad"),
            namespace_files!(@one $locale, "staff"),
            namespace_files!(@one $locale, "fm27"),
            namespace_files!(@one $locale, "desktop"),
            namespace_files!(@one $locale, "howTo"),
            namespace_files!(@one $locale, "home"),
            namespace_files!(@one $locale, "faq"),
            namespace_files!(@one $locale, "download"),
            namespace_files!(@one $locale, "howToPages"),
            namespace_files!(@one $locale, "compare"),
            namespace_files!(@one $locale, "meta"),
            namespace_files!(@one $locale, "examples"),
        ]
    };
    (@one $locale:literal, $ns:literal) => {
        (
            $ns,
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../packages/ui/i18n/messages/",
                $locale,
                "/",
                $ns,
                ".json"
            )),
        )
    };
}

/// (namespace, JSON) for every namespace.
pub type NamespaceFiles = [(&'static str, &'static str); 20];

#[cfg(not(target_arch = "wasm32"))]
static ENGLISH: NamespaceFiles = namespace_files!("en");

/// Every locale's files, for native builds.
#[cfg(not(target_arch = "wasm32"))]
pub fn embedded_files(locale: Locale) -> &'static NamespaceFiles {
    static FR: NamespaceFiles = namespace_files!("fr");
    static DE: NamespaceFiles = namespace_files!("de");
    static ES: NamespaceFiles = namespace_files!("es");
    static ES419: NamespaceFiles = namespace_files!("es-419");
    static PT: NamespaceFiles = namespace_files!("pt");
    static IT: NamespaceFiles = namespace_files!("it");
    static NL: NamespaceFiles = namespace_files!("nl");
    static DA: NamespaceFiles = namespace_files!("da");
    static SV: NamespaceFiles = namespace_files!("sv");
    static NB: NamespaceFiles = namespace_files!("nb");
    static PL: NamespaceFiles = namespace_files!("pl");
    static TR: NamespaceFiles = namespace_files!("tr");
    static EL: NamespaceFiles = namespace_files!("el");
    static RU: NamespaceFiles = namespace_files!("ru");
    static AR: NamespaceFiles = namespace_files!("ar");
    static ID: NamespaceFiles = namespace_files!("id");
    static JA: NamespaceFiles = namespace_files!("ja");
    static KO: NamespaceFiles = namespace_files!("ko");
    static ZH: NamespaceFiles = namespace_files!("zh");
    match locale {
        Locale::En => &ENGLISH,
        Locale::Fr => &FR,
        Locale::De => &DE,
        Locale::Es => &ES,
        Locale::Es419 => &ES419,
        Locale::Pt => &PT,
        Locale::It => &IT,
        Locale::Nl => &NL,
        Locale::Da => &DA,
        Locale::Sv => &SV,
        Locale::Nb => &NB,
        Locale::Pl => &PL,
        Locale::Tr => &TR,
        Locale::El => &EL,
        Locale::Ru => &RU,
        Locale::Ar => &AR,
        Locale::Id => &ID,
        Locale::Ja => &JA,
        Locale::Ko => &KO,
        Locale::Zh => &ZH,
    }
}

/// Flatten a namespace's JSON to (dotted key, message) pairs: {"a":{"b":"B"}} -> ("ns.a.b", "B").
pub fn flatten(prefix: &str, value: &serde_json::Value, out: &mut Vec<(String, String)>) {
    match value {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                let key = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
                flatten(&key, v, out);
            }
        }
        serde_json::Value::String(s) => out.push((prefix.to_string(), s.clone())),
        _ => {}
    }
}

/// Every message of a set of namespace files, flattened.
pub fn flatten_files(files: &NamespaceFiles) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (ns, json) in files {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(json) {
            flatten(ns, &value, &mut out);
        }
    }
    out
}

/// A locale's messages as the browser bundle: one flat JSON object, English under any key the
/// locale lacks.
#[cfg(not(target_arch = "wasm32"))]
pub fn bundle_json(locale: Locale) -> String {
    let catalog = Catalog::embedded(locale);
    let map: std::collections::BTreeMap<&String, &String> = catalog.messages.iter().collect();
    serde_json::to_string(&map).unwrap_or_default()
}

/// The messages of one locale, with English under any key it lacks.
#[derive(Debug)]
pub struct Catalog {
    locale: Locale,
    messages: HashMap<String, String>,
}

impl Catalog {
    /// English (native builds; the browser loads it as a bundle).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn english() -> Catalog {
        Catalog { locale: DEFAULT_LOCALE, messages: flatten_files(&ENGLISH).into_iter().collect() }
    }

    /// No messages: every key shows as itself. The browser's catalog when no bundle could load.
    pub fn empty(locale: Locale) -> Catalog {
        Catalog { locale, messages: HashMap::new() }
    }

    /// `locale` from flat (key, message) pairs, over English in native builds.
    pub fn with_messages(locale: Locale, messages: impl IntoIterator<Item = (String, String)>) -> Catalog {
        #[cfg(not(target_arch = "wasm32"))]
        let mut catalog = Catalog::english();
        #[cfg(target_arch = "wasm32")]
        let mut catalog = Catalog::empty(locale);
        catalog.locale = locale;
        catalog.messages.extend(messages);
        catalog
    }

    /// `locale` from a bundle (`bundle_json`, which already holds the English fallbacks).
    pub fn from_bundle(locale: Locale, json: &str) -> Catalog {
        let messages = serde_json::from_str::<HashMap<String, String>>(json).unwrap_or_default();
        Catalog { locale, messages }
    }

    /// Any locale, from the embedded files (native builds).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn embedded(locale: Locale) -> Catalog {
        if locale == DEFAULT_LOCALE {
            return Catalog::english();
        }
        Catalog::with_messages(locale, flatten_files(embedded_files(locale)))
    }

    pub fn locale(&self) -> Locale {
        self.locale
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.messages.get(key).map(String::as_str)
    }

    pub fn has(&self, key: &str) -> bool {
        self.messages.contains_key(key)
    }

    /// The message's parts (text and tags) with its arguments filled in. A missing key gives the
    /// key itself, like next-intl's fallback; a message that does not parse is shown as written.
    pub fn parts(&self, key: &str, args: &[(&str, Arg)]) -> Vec<Part> {
        let Some(message) = self.get(key) else {
            return vec![Part::Text(key.to_string())];
        };
        match icu::parse(message) {
            Ok(nodes) => format_parts(&nodes, args, self.locale),
            Err(_) => vec![Part::Text(message.to_string())],
        }
    }

    /// The message as plain text (tags dropped, their contents kept).
    pub fn format(&self, key: &str, args: &[(&str, Arg)]) -> String {
        let mut out = String::new();
        for part in self.parts(key, args) {
            part.push_text(&mut out);
        }
        out
    }
}

/// A catalog shared between the reactive owner tree and closures.
pub type SharedCatalog = Arc<Catalog>;

/// Every key of a set of files, with its parsed arguments (for the tests).
#[cfg(not(target_arch = "wasm32"))]
pub fn arguments_by_key(files: &NamespaceFiles) -> Result<HashMap<String, BTreeSet<String>>, String> {
    let mut out = HashMap::new();
    for (key, message) in flatten_files(files) {
        let nodes = icu::parse(&message).map_err(|e| format!("{key}: {e}: {message}"))?;
        let mut args = BTreeSet::new();
        icu::arguments_of(&nodes, &mut args);
        out.insert(key, args);
    }
    Ok(out)
}

/// The namespaces, for callers that need them.
pub fn namespaces() -> &'static [&'static str] {
    &NAMESPACES
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::locales::LOCALES;
    use std::path::Path;

    fn messages_dir() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/i18n/messages")
    }

    #[test]
    fn every_locale_has_every_namespace_file() {
        for locale in LOCALES {
            for ns in NAMESPACES {
                let file = messages_dir().join(locale.code()).join(format!("{ns}.json"));
                assert!(file.exists(), "{}/{ns}.json", locale.code());
            }
        }
    }

    #[test]
    fn english_messages_are_valid_icu() {
        arguments_by_key(&ENGLISH).unwrap();
    }

    #[test]
    fn every_locale_has_the_same_keys_and_arguments_as_english() {
        let english = arguments_by_key(&ENGLISH).unwrap();
        let mut problems = Vec::new();
        for locale in LOCALES.into_iter().filter(|l| *l != DEFAULT_LOCALE) {
            let translated = match arguments_by_key(embedded_files(locale)) {
                Ok(t) => t,
                Err(e) => {
                    problems.push(format!("{}: invalid ICU: {e}", locale.code()));
                    continue;
                }
            };
            for key in english.keys() {
                if !translated.contains_key(key) {
                    problems.push(format!("{}: missing {key}", locale.code()));
                }
            }
            for (key, args) in &translated {
                match english.get(key) {
                    None => problems.push(format!("{}: extra {key}", locale.code())),
                    Some(source) if source != args => {
                        problems.push(format!("{}: {key} arguments {args:?} != {source:?}", locale.code()))
                    }
                    _ => {}
                }
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    #[test]
    fn missing_keys_fall_back_to_english() {
        let catalog = Catalog::with_messages(Locale::Da, [("common.close".to_string(), "Luk".to_string())]);
        assert_eq!(catalog.format("common.close", &[]), "Luk");
        assert_eq!(catalog.format("common.cancel", &[]), "Cancel");
        assert_eq!(catalog.format("common.nope", &[]), "common.nope");
    }

    #[test]
    fn bundles_round_trip() {
        let json = bundle_json(Locale::Da);
        let catalog = Catalog::from_bundle(Locale::Da, &json);
        assert_eq!(catalog.messages, Catalog::embedded(Locale::Da).messages);
        assert_ne!(catalog.format("chrome.nav.players", &[]), "Players");
        assert_eq!(Catalog::from_bundle(Locale::En, &bundle_json(Locale::En)).messages, Catalog::english().messages);
    }

    #[test]
    fn formats_real_messages() {
        let en = Catalog::english();
        assert_eq!(
            en.format("chrome.playerCount.imported", &[
                ("count", Arg::from(1234)),
                ("shown", Arg::from("1,234")),
                ("total", Arg::from("")),
                ("hasTotal", Arg::from("no")),
            ]),
            "1,234 players imported"
        );
        assert_eq!(en.format("common.pagination.range", &[("from", 1.into()), ("to", 10.into()), ("total", 1234.into())]), "1–10 of 1,234");
        let ru = Catalog::embedded(Locale::Ru);
        let one = ru.format("players.selectedCount", &[("count", 21.into())]);
        let few = ru.format("players.selectedCount", &[("count", 22.into())]);
        assert_ne!(one, few);
    }
}
