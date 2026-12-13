//! Translations without a UI framework (port of packages/ui/i18n): the languages, the ICU message
//! parser and formatter, plural rules, number and date formatting, and the message catalogs. See
//! packages/ui/i18n/README.md for the rules (whole sentences with placeholders, FM's own terms in
//! the `fm` namespace, no em dashes).
//!
//! The website's Leptos layer (`scoutreporter_ui::i18n`) re-exports these modules and adds its
//! reactive translator; the native desktop app uses them directly.
//!
//! ```
//! use scoutreporter_i18n::{Arg, Catalog, Locale};
//!
//! let catalog = Catalog::embedded(Locale::Da);
//! let n = catalog.format("players.selectedCount", &[("count", Arg::from(3))]);
//! assert!(!n.is_empty());
//! ```

pub mod date;
pub mod format;
pub mod icu;
pub mod locales;
pub mod messages;
pub mod namespaces;
pub mod number;
pub mod paths;
pub mod plural;

pub use format::{Arg, Part};
pub use locales::{DEFAULT_LOCALE, LOCALES, Locale};
pub use messages::{Catalog, SharedCatalog};
pub use number::NumberOptions;
