//! Right to left. iced lays everything out left to right, so screens build rows, alignment and
//! padding through [`Dir`], which mirrors them for Arabic. Text itself is shaped by cosmic-text
//! (bidi within a paragraph works); only the layout needs this.
//!
//! Rules (as the website's logical CSS: `ms-`, `ps-`, `text-start`):
//! - Use `dir.row(..)` instead of `row![..]` for any row whose order means something (label then
//!   value, name then actions, table cells). Order the children as for left to right.
//! - Use `dir.start()` / `dir.end()` for horizontal alignment and `dir.pad(..)` for padding that
//!   differs between the sides.
//! - Pitches, position maps and charts stay left to right: do not pass them through `Dir`.
//! - Numbers, FM positions ("AM (R)") and scores stay left to right inside Arabic text (the bidi
//!   algorithm does that for digits and Latin letters).

use iced::alignment::Horizontal;
use iced::widget::{Row, row};
use iced::{Element, Padding};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dir {
    pub rtl: bool,
}

impl Dir {
    pub const LTR: Dir = Dir { rtl: false };
    pub const RTL: Dir = Dir { rtl: true };

    /// A row with its children in reading order: mirrored for right to left.
    pub fn row<'a, M: 'a>(self, children: impl IntoIterator<Item = Element<'a, M>>) -> Row<'a, M> {
        let mut items: Vec<Element<'a, M>> = children.into_iter().collect();
        if self.rtl {
            items.reverse();
        }
        row(items)
    }

    /// Items in reading order (for building other containers).
    pub fn order<T>(self, mut items: Vec<T>) -> Vec<T> {
        if self.rtl {
            items.reverse();
        }
        items
    }

    /// Where lines start: left, or right for right to left.
    pub fn start(self) -> Horizontal {
        if self.rtl { Horizontal::Right } else { Horizontal::Left }
    }

    /// Where lines end.
    pub fn end(self) -> Horizontal {
        if self.rtl { Horizontal::Left } else { Horizontal::Right }
    }

    /// The start alignment as text alignment.
    pub fn text_start(self) -> iced::widget::text::Alignment {
        if self.rtl { iced::widget::text::Alignment::Right } else { iced::widget::text::Alignment::Left }
    }

    pub fn text_end(self) -> iced::widget::text::Alignment {
        if self.rtl { iced::widget::text::Alignment::Left } else { iced::widget::text::Alignment::Right }
    }

    /// Padding by logical sides (CSS `padding-block-start`, `padding-inline-end`, ...).
    pub fn pad(self, top: f32, end: f32, bottom: f32, start: f32) -> Padding {
        let (left, right) = if self.rtl { (end, start) } else { (start, end) };
        Padding { top, right, bottom, left }
    }

    /// Only start padding (`ps-*`).
    pub fn pad_start(self, start: f32) -> Padding {
        self.pad(0.0, 0.0, 0.0, start)
    }

    /// Only end padding (`pe-*`).
    pub fn pad_end(self, end: f32) -> Padding {
        self.pad(0.0, end, 0.0, 0.0)
    }

    /// A "forward" arrow for the reading direction (pagination, breadcrumbs).
    pub fn forward(self) -> &'static str {
        if self.rtl { "\u{2190}" } else { "\u{2192}" }
    }

    pub fn back(self) -> &'static str {
        if self.rtl { "\u{2192}" } else { "\u{2190}" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrors_order_alignment_and_padding() {
        assert_eq!(Dir::RTL.order(vec![1, 2, 3]), vec![3, 2, 1]);
        assert_eq!(Dir::LTR.order(vec![1, 2, 3]), vec![1, 2, 3]);
        assert_eq!(Dir::RTL.start(), Horizontal::Right);
        assert_eq!(Dir::LTR.start(), Horizontal::Left);
        let p = Dir::RTL.pad(1.0, 2.0, 3.0, 4.0);
        assert_eq!((p.top, p.right, p.bottom, p.left), (1.0, 4.0, 3.0, 2.0));
        let p = Dir::LTR.pad_start(8.0);
        assert_eq!((p.left, p.right), (8.0, 0.0));
    }
}
