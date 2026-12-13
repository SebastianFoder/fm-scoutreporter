//! How wide a line of text is drawn, so table columns can be as wide as their content (the
//! website's tables size columns to their content; iced needs widths up front).

use iced::advanced::graphics::text::Paragraph;
use iced::advanced::text::{self, Paragraph as _};
use iced::{Font, Pixels, Size};

/// The width of `s` on one line at `size` px in `font` (with the app's font fallbacks).
pub fn width(s: &str, size: f32, font: Font) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    let p = Paragraph::with_text(text::Text {
        content: s,
        bounds: Size::INFINITE,
        size: Pixels(size),
        line_height: text::LineHeight::default(),
        font,
        align_x: text::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    });
    p.min_width().ceil()
}

/// The widest of `items` (texts at one size and font). Measures only the longest few by characters,
/// which is enough for a column of similar values.
pub fn widest<'s>(items: impl Iterator<Item = &'s str>, size: f32, font: Font) -> f32 {
    let mut longest: Vec<&str> = items.collect();
    longest.sort_unstable_by_key(|s| std::cmp::Reverse(s.chars().count()));
    longest.dedup();
    longest.iter().take(6).map(|s| width(s, size, font)).fold(0.0, f32::max)
}
