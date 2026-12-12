//! Shared widgets in the website's style. Every screen builds from these (see ARCHITECTURE.md).
//!
//! - [`button`]: the website's Button (primary, outline, solid alt, ghost, red, link, icon).
//! - [`segmented`]: a row of two to four mutually exclusive options.
//! - [`notice`]: warning notice, error box, success box.
//! - [`overlay`]: modal and side panel over the screen.
//! - [`grade`]: the letter grade stamp (S++ to F).
//! - [`attribute`]: an attribute value cell with its colour band.
//! - [`position_map`], [`pitch`]: drawn on a canvas, always left to right.
//! - [`table`]: the virtualised table (40,000 rows; sticky header; sorting; keyboard).
//! - [`rich`]: messages with `<b>` and `<link>` tags as text spans.
//! - [`ellipsis`]: one line of text cut with "…"; [`text_width`] measures text.
//! - [`focus`]: puts a button or any control in the Tab order, with a focus ring.
//! - [`dropdown`]: a panel that opens under a button; [`flag`]: the language flags.
//! - [`selectable`]: wraps a text so the user can select and copy it (player and staff views).
//!
//! The text helpers below set the website's sizes and fonts.

pub mod attribute;
pub mod button;
pub mod dropdown;
pub mod ellipsis;
pub mod flag;
pub mod focus;
pub mod grade;
pub mod notice;
pub mod overlay;
pub mod pitch;
pub mod position_map;
pub mod rich;
pub mod segmented;
pub mod selectable;
pub mod table;

pub use ellipsis::ellipsis;
pub use focus::focusable;
pub use selectable::selectable;

use std::cell::RefCell;
use std::collections::HashMap;

use iced::widget::{Container, Text, container, text};
use iced::{Element, Font, Length};

use crate::fonts;
use crate::rtl::Dir;
use crate::theme;

/// Body text (15px).
pub fn body<'a>(s: impl text::IntoFragment<'a>) -> Text<'a> {
    text(s).size(theme::TEXT).font(fonts::REGULAR)
}

/// `text-sm` (14px).
pub fn sm<'a>(s: impl text::IntoFragment<'a>) -> Text<'a> {
    text(s).size(theme::SM).font(fonts::REGULAR)
}

/// Secondary text (13px, muted).
pub fn small<'a>(s: impl text::IntoFragment<'a>) -> Text<'a> {
    text(s).size(theme::SMALL).font(fonts::REGULAR).style(theme::muted)
}

/// Semibold `text-sm`.
pub fn strong<'a>(s: impl text::IntoFragment<'a>) -> Text<'a> {
    text(s).size(theme::SM).font(fonts::SEMIBOLD)
}

/// A page title (`text-[1.6rem] font-bold`).
pub fn title<'a>(s: impl text::IntoFragment<'a>) -> Text<'a> {
    text(s).size(theme::TITLE).font(fonts::BOLD)
}

/// `.section-title`: condensed semibold.
pub fn section_title<'a>(s: impl text::IntoFragment<'a>) -> Text<'a> {
    text(s).size(theme::SECTION).font(fonts::SECTION)
}

/// Text that fills the width and starts at the reading start (wrapped paragraphs), with the
/// website's line spacing ([`theme::LEADING`]).
pub fn para<'a>(s: impl text::IntoFragment<'a>, dir: Dir) -> Text<'a> {
    sm(s).width(Length::Fill).align_x(dir.text_start()).line_height(theme::LEADING)
}

/// A muted paragraph.
pub fn para_muted<'a>(s: impl text::IntoFragment<'a>, dir: Dir) -> Text<'a> {
    small(s).width(Length::Fill).align_x(dir.text_start()).line_height(theme::LEADING)
}

/// `.panel`.
pub fn panel<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Container<'a, M> {
    container(content).style(theme::panel).width(Length::Fill)
}

/// A 1px rule in the border colour.
pub fn hr<'a, M: 'a>() -> Container<'a, M> {
    container(iced::widget::space()).height(1).width(Length::Fill).style(theme::divider)
}

/// The page header: title, description, and an optional action at the end (PageHeader.tsx).
pub fn page_header<'a, M: 'a>(title_text: String, intro: Option<Element<'a, M>>, aside: Option<Element<'a, M>>, dir: Dir) -> Element<'a, M> {
    let mut col = iced::widget::column![title(title_text).width(Length::Fill).align_x(dir.text_start())].spacing(4).align_x(dir.start());
    if let Some(intro) = intro {
        col = col.push(container(intro).max_width(760));
    }
    let col = container(col).width(Length::Fill).align_x(dir.start());
    match aside {
        Some(a) => dir.row([col.into(), a]).spacing(12).align_y(iced::alignment::Vertical::Bottom).into(),
        None => col.into(),
    }
}

/// A screen's content: centred, at most `max` wide, with the website's page padding, scrolling.
pub fn page<'a, M: 'a>(content: impl Into<Element<'a, M>>, max: f32) -> Element<'a, M> {
    let inner = container(container(content).max_width(max).width(Length::Fill)).padding([24, 20]).center_x(Length::Fill);
    iced::widget::scrollable(inner).id(PAGE_ID).style(theme::scrollbars).height(Length::Fill).width(Length::Fill).into()
}

/// The id of [`page`]'s scrollable (test automation scrolls it).
pub const PAGE_ID: &str = "page";

/// A hover title in the app's style (the website's `title` attributes and tooltips). Every screen
/// uses this one, so tooltips look and behave the same everywhere.
pub fn tip<'a, M: 'a>(content: impl Into<Element<'a, M>>, label: impl text::IntoFragment<'a>, position: iced::widget::tooltip::Position) -> Element<'a, M> {
    iced::widget::tooltip(content, container(small(label)).padding([4, 8]).max_width(320).style(theme::floating), position).gap(4).into()
}

/// A hover title that waits a moment before it shows, as a browser's `title` does: for labels
/// that are often readable already (a cut table header, a button's own name).
pub fn title_tip<'a, M: 'a>(content: impl Into<Element<'a, M>>, label: impl text::IntoFragment<'a>, position: iced::widget::tooltip::Position) -> Element<'a, M> {
    iced::widget::tooltip(content, container(small(label)).padding([4, 8]).max_width(320).style(theme::floating), position)
        .gap(4)
        .delay(std::time::Duration::from_millis(500))
        .into()
}

thread_local! {
    static WIDTHS: RefCell<HashMap<(String, u32, Font), f32>> = RefCell::new(HashMap::new());
}

/// The width of `s` on one line at `size` px in `font` (measured once, then remembered). For
/// layouts that must decide before iced lays them out (the header).
pub fn text_width(s: &str, size: f32, font: Font) -> f32 {
    use iced::advanced::text::Paragraph as _;
    let key = (s.to_string(), size.to_bits(), font);
    if let Some(w) = WIDTHS.with(|m| m.borrow().get(&key).copied()) {
        return w;
    }
    let p: iced::advanced::graphics::text::Paragraph = ellipsis::cut(s, size, font, f32::INFINITY).1;
    let w = p.min_bounds().width;
    WIDTHS.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() > 2000 {
            m.clear();
        }
        m.insert(key, w);
    });
    w
}
