//! Fonts: Sofia Sans (the website's UI face) and Sofia Sans Semi Condensed (section titles),
//! bundled as static TTFs made by scripts/make-fonts.py (tabular figures by default, no ligatures,
//! as the website sets them). Sofia Sans has no Arabic, Chinese, Japanese or Korean: those fall back
//! to Windows' fonts (Segoe UI for Arabic, Microsoft YaHei UI, Yu Gothic, Malgun Gothic), picked by
//! cosmic-text per script and by the app's language for Han characters (see [`set_language`]).

use std::borrow::Cow;

use iced::Font;
use iced::font::{Family, Weight};

pub const SOFIA_REGULAR: &[u8] = include_bytes!("../assets/fonts/SofiaSans-Regular.ttf");
pub const SOFIA_MEDIUM: &[u8] = include_bytes!("../assets/fonts/SofiaSans-Medium.ttf");
pub const SOFIA_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/SofiaSans-SemiBold.ttf");
pub const SOFIA_BOLD: &[u8] = include_bytes!("../assets/fonts/SofiaSans-Bold.ttf");
pub const CONDENSED_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/SofiaSansSemiCondensed-SemiBold.ttf");
pub const CONDENSED_BOLD: &[u8] = include_bytes!("../assets/fonts/SofiaSansSemiCondensed-Bold.ttf");

/// Every bundled font, for iced's settings.
pub fn all() -> Vec<Cow<'static, [u8]>> {
    [SOFIA_REGULAR, SOFIA_MEDIUM, SOFIA_SEMIBOLD, SOFIA_BOLD, CONDENSED_SEMIBOLD, CONDENSED_BOLD].into_iter().map(Cow::Borrowed).collect()
}

const SOFIA: Family = Family::Name("Sofia Sans");
const CONDENSED: Family = Family::Name("Sofia Sans Semi Condensed");

/// Body text.
pub const REGULAR: Font = Font { family: SOFIA, ..Font::DEFAULT };
/// `font-medium`: the header's quiet controls (language, Settings), small labels.
pub const MEDIUM: Font = Font { family: SOFIA, weight: Weight::Medium, ..Font::DEFAULT };
/// `font-semibold`: labels, names, buttons.
pub const SEMIBOLD: Font = Font { family: SOFIA, weight: Weight::Semibold, ..Font::DEFAULT };
/// `font-bold`: page titles.
pub const BOLD: Font = Font { family: SOFIA, weight: Weight::Bold, ..Font::DEFAULT };
/// `.section-title`: condensed, semibold.
pub const SECTION: Font = Font { family: CONDENSED, weight: Weight::Semibold, ..Font::DEFAULT };
/// Condensed bold (grade stamps, numbers on the pitch).
pub const CONDENSED_HEAVY: Font = Font { family: CONDENSED, weight: Weight::Bold, ..Font::DEFAULT };

/// Tell the text engine the app's language, so Han characters fall back to the font for that
/// language (Yu Gothic for Japanese, Malgun Gothic for Korean, Microsoft YaHei for Chinese), as the
/// website's `:lang()` font lists do. Windows' own language decides otherwise.
pub fn set_language(bcp47: &str) {
    use iced::advanced::graphics::text::{cosmic_text, font_system};
    let Ok(mut system) = font_system().write() else { return };
    let raw = system.raw();
    if raw.locale() == bcp47 {
        return;
    }
    let old = std::mem::replace(raw, cosmic_text::FontSystem::new_with_locale_and_db(bcp47.to_string(), cosmic_text::fontdb::Database::new()));
    let (_, db) = old.into_locale_and_db();
    *raw = cosmic_text::FontSystem::new_with_locale_and_db(bcp47.to_string(), db);
}
