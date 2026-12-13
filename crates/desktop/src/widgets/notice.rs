//! Notice.tsx and the Scans page's status boxes: an icon, a bold title and muted text.
//!
//! - [`notice`]: a warning on a light gold tint.
//! - [`alert`]: an error (red border, red icon).
//! - [`success`]: a finished action (green check on the surface).

use iced::widget::{column, container};
use iced::{Alignment, Element, Length, Padding};

use crate::icons::{self, Icon};
use crate::rtl::Dir;
use crate::theme;
use crate::widgets::{para, para_muted};

fn boxed<'a, M: 'a>(
    icon: Icon,
    icon_style: fn(&iced::Theme, iced::widget::svg::Status) -> iced::widget::svg::Style,
    style: fn(&iced::Theme) -> container::Style,
    body: Element<'a, M>,
    dir: Dir,
) -> Element<'a, M> {
    let i: Element<'a, M> = container(icons::icon(icon, 16.0).style(icon_style)).padding(Padding { top: 2.0, ..Padding::ZERO }).into();
    container(dir.row([i, body]).spacing(10).align_y(Alignment::Start))
        .padding([12, 16])
        .width(Length::Fill)
        .style(style)
        .into()
}

/// A title and lines of text under it.
pub fn text_body<'a, M: 'a>(title: String, lines: Vec<String>, dir: Dir) -> Element<'a, M> {
    let mut col = column![para(title, dir).font(crate::fonts::SEMIBOLD)].spacing(2).width(Length::Fill);
    for l in lines {
        col = col.push(para_muted(l, dir).size(theme::SM));
    }
    col.into()
}

/// Warning: gold.
pub fn notice<'a, M: 'a>(title: String, body: impl Into<String>, dir: Dir) -> Element<'a, M> {
    boxed(Icon::Alert, icons::ink, theme::notice, text_body(title, vec![body.into()], dir), dir)
}

/// Warning with any content under the title.
pub fn notice_with<'a, M: 'a>(body: Element<'a, M>, dir: Dir) -> Element<'a, M> {
    boxed(Icon::Alert, icons::ink, theme::notice, body, dir)
}

/// Error: red.
pub fn alert<'a, M: 'a>(body: Element<'a, M>, dir: Dir) -> Element<'a, M> {
    boxed(Icon::Alert, icons::red, theme::alert, body, dir)
}

/// Done: a green check on the surface.
pub fn success<'a, M: 'a>(body: Element<'a, M>, dir: Dir) -> Element<'a, M> {
    boxed(Icon::CircleCheck, icons::positive, theme::status_box, body, dir)
}
