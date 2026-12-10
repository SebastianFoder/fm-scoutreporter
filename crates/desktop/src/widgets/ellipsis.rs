//! One line of text, cut with an ellipsis ("…") where it does not fit (CSS `white-space: nowrap;
//! text-overflow: ellipsis`). iced's own text either wraps or overflows its box.
//!
//! ```ignore
//! ellipsis(tr.t("fm.attributes.offTheBall")).size(theme::TINY).font(fonts::SEMIBOLD).style(theme::muted)
//! ```
//!
//! The cut is worked out at layout, when the width is known, and kept until the text or the width
//! changes. Pair it with [`crate::widgets::tip`] so the whole text can still be read.

use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, Paragraph as _};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::renderer;
use iced::alignment::{Horizontal, Vertical};
use iced::{Element, Font, Length, Pixels, Point, Rectangle, Size, Theme, mouse};

/// The mark put where text is cut.
pub const MARK: &str = "\u{2026}";

pub struct Ellipsis {
    content: String,
    size: f32,
    font: Font,
    width: Length,
    align_x: Horizontal,
    style: Option<fn(&Theme) -> iced::widget::text::Style>,
}

/// `content` on one line, cut with "…" to the width it gets.
pub fn ellipsis(content: impl Into<String>) -> Ellipsis {
    Ellipsis { content: content.into(), size: crate::theme::SM, font: crate::fonts::REGULAR, width: Length::Shrink, align_x: Horizontal::Left, style: None }
}

impl Ellipsis {
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn font(mut self, font: Font) -> Self {
        self.font = font;
        self
    }

    /// `Shrink` (default) takes the text's width, at most what the parent allows; `Fill` takes all.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Where the text sits in a wider box.
    pub fn align_x(mut self, align: Horizontal) -> Self {
        self.align_x = align;
        self
    }

    /// The colour, as `text(..).style(..)` (`theme::muted`, `theme::ink`, ...).
    pub fn style(mut self, style: fn(&Theme) -> iced::widget::text::Style) -> Self {
        self.style = Some(style);
        self
    }
}

struct State<P> {
    /// What the cut was worked out for: text, size, font, width.
    key: Option<(String, u32, Font, u32)>,
    paragraph: P,
}

fn paragraph<P: text::Paragraph<Font = Font>>(content: &str, size: f32, font: Font) -> P {
    P::with_text(text::Text {
        content,
        bounds: Size::INFINITE,
        size: Pixels(size),
        line_height: text::LineHeight::default(),
        font,
        align_x: text::Alignment::Left,
        align_y: Vertical::Top,
        shaping: text::Shaping::default(),
        wrapping: text::Wrapping::None,
    })
}

/// The longest start of `content` that fits `max` with the mark after it (at least the mark).
pub fn cut<P: text::Paragraph<Font = Font>>(content: &str, size: f32, font: Font, max: f32) -> (String, P) {
    let full: P = paragraph(content, size, font);
    if full.min_bounds().width <= max + 0.5 {
        return (content.to_string(), full);
    }
    // Char boundaries; binary search for the most that still fits.
    let ends: Vec<usize> = content.char_indices().map(|(i, _)| i).skip(1).collect();
    let make = |n: usize| -> String {
        let end = if n == 0 { 0 } else { ends[n - 1] };
        format!("{}{MARK}", content[..end].trim_end())
    };
    let (mut lo, mut hi) = (0usize, ends.len());
    let mut best = (make(0), paragraph::<P>(&make(0), size, font));
    while lo <= hi {
        let mid = (lo + hi) / 2;
        let s = make(mid);
        let p: P = paragraph(&s, size, font);
        if p.min_bounds().width <= max + 0.5 {
            best = (s, p);
            lo = mid + 1;
        } else if mid == 0 {
            break;
        } else {
            hi = mid - 1;
        }
    }
    best
}

impl<M, Renderer> Widget<M, Theme, Renderer> for Ellipsis
where
    Renderer: text::Renderer<Font = Font>,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State<Renderer::Paragraph>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::<Renderer::Paragraph> { key: None, paragraph: Default::default() })
    }

    fn size(&self) -> Size<Length> {
        Size { width: self.width, height: Length::Shrink }
    }

    fn layout(&mut self, tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let limits = limits.width(self.width);
        let max = limits.max().width;
        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();
        let key = (self.content.clone(), self.size.to_bits(), self.font, max.to_bits());
        if state.key.as_ref() != Some(&key) {
            state.paragraph = cut(&self.content, self.size, self.font, max).1;
            state.key = Some(key);
        }
        let b = state.paragraph.min_bounds();
        layout::Node::new(limits.resolve(self.width, Length::Shrink, Size::new(b.width.min(max), b.height)))
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, defaults: &renderer::Style, layout: Layout<'_>, _cursor: mouse::Cursor, viewport: &Rectangle) {
        let state = tree.state.downcast_ref::<State<Renderer::Paragraph>>();
        let bounds = layout.bounds();
        let size = state.paragraph.min_bounds();
        let x = match self.align_x {
            Horizontal::Left => bounds.x,
            Horizontal::Center => bounds.center_x() - size.width / 2.0,
            Horizontal::Right => bounds.x + bounds.width - size.width,
        };
        let color = self.style.and_then(|s| s(theme).color).unwrap_or(defaults.text_color);
        let Some(clip) = bounds.expand(1.0).intersection(viewport) else { return };
        renderer.fill_paragraph(&state.paragraph, Point::new(x, bounds.y), color, clip);
    }

    fn operate(&mut self, _tree: &mut Tree, layout: Layout<'_>, _renderer: &Renderer, operation: &mut dyn Operation) {
        operation.text(None, layout.bounds(), &self.content);
    }
}

impl<'a, M: 'a, Renderer> From<Ellipsis> for Element<'a, M, Theme, Renderer>
where
    Renderer: text::Renderer<Font = Font> + 'a,
{
    fn from(e: Ellipsis) -> Self {
        Element::new(e)
    }
}
