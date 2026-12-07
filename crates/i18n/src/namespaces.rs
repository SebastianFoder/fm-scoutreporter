//! Message namespaces (port of packages/ui/i18n/namespaces.ts): one JSON file per namespace per
//! locale, in packages/ui/i18n/messages/<locale>/<ns>.json. `en` is the source; the other locales
//! have the same keys (the tests in messages.rs check).
//!
//! In Next.js only the client namespaces were sent to the browser. The Leptos app renders every
//! page in the browser too (it replaces the prerendered markup), so all of them are in the
//! per-locale bundle; the split is kept for documentation and for the desktop app.

/// Used by interactive components.
pub const CLIENT_NAMESPACES: [&str; 13] = [
    // Shared words and small shared components (buttons, modal, pagination, grades).
    "common",
    // The header (nav, language picker, theme), footer.
    "chrome",
    // Football Manager's own terms, generated from FM's translations (scripts/fm-terms).
    "fm",
    // Settings panel: weights, highlighted attributes, attribute colours, look.
    "settings",
    // CSV import panels and the data providers' messages.
    "importer",
    // Players screens: list, profile, side panel, compare.
    "players",
    // Player search: source bar, criteria, saved views, shortlists, compare extras, signing trial.
    "scouting",
    "bestXi",
    "squad",
    "staff",
    // FM27 role and development panels.
    "fm27",
    // Desktop app only screens.
    "desktop",
    // The how-to guides (features/how_to_use).
    "howTo",
];

/// Page copy of the website's content pages.
pub const SERVER_NAMESPACES: [&str; 7] = ["home", "faq", "download", "howToPages", "compare", "meta", "examples"];

/// Every namespace.
pub const NAMESPACES: [&str; 20] = [
    "common", "chrome", "fm", "settings", "importer", "players", "scouting", "bestXi", "squad", "staff", "fm27",
    "desktop", "howTo", "home", "faq", "download", "howToPages", "compare", "meta", "examples",
];
