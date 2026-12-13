//! Cells shared by the staff screens (port of StaffCells.tsx): the rating cell on its colour band,
//! the score cell with its grade stamp, and the few Lucide icons only these screens use.

use iced::widget::svg::Svg;
use iced::widget::tooltip::Position;
use iced::widget::{button as iced_button, container, text};
use iced::{Alignment, Border, Element, Length, Theme};
use scoutreporter_core::settings::{AttributeBand, Thresholds, band_for_value};
use scoutreporter_core::staff::staff_attributes::StaffRating;
use scoutreporter_core::staff::staff_roles::StaffRoleScore;

use super::text::{self as copy, ValueMode};
use crate::fonts;
use crate::i18n::Tr;
use crate::icons::{self, Icon};
use crate::rtl::Dir;
use crate::theme::{self, Band, colors};
use crate::widgets::grade::{self, StampSize};

fn band_colors(theme: &Theme, band: AttributeBand) -> Band {
    let c = colors(theme);
    match band {
        AttributeBand::Excellent => c.attr_excellent,
        AttributeBand::Good => c.attr_good,
        AttributeBand::Average => c.attr_average,
        AttributeBand::Low => c.attr_low,
    }
}

/// An en dash for "no value".
pub fn dash<'a, M: 'a>() -> Element<'a, M> {
    text("\u{2013}").size(theme::SMALL).style(theme::muted).into()
}

/// The width of an attribute chip with `label` (`.attr`: at least 28 px, 5 px each side).
pub fn chip_width(label: &str) -> f32 {
    (crate::widgets::text_width(label, theme::SMALL, fonts::SEMIBOLD) + 10.0).max(28.0)
}

/// An attribute: the word or range on its colour band (`.attr` with `data-band`).
pub fn rating<'a, M: 'a>(r: Option<&StaffRating>, mode: ValueMode, t: &Thresholds) -> Element<'a, M> {
    let Some(r) = r else { return dash() };
    let band = band_for_value(r.value, t);
    let s = copy::rating_text(r, mode);
    let w = chip_width(&s);
    let label = text(s).size(theme::SMALL).font(fonts::SEMIBOLD).wrapping(text::Wrapping::None);
    container(label.style(move |t: &Theme| text::Style { color: Some(band_colors(t, band).ink) }))
        .center_x(w)
        .center_y(22)
        .style(move |t: &Theme| container::Style {
            background: Some(band_colors(t, band).fill.into()),
            border: Border { radius: 3.0.into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// A role score: the 1-20 value ("*" when some of the role's attributes were missing) and its
/// grade stamp.
pub fn score<'a, M: 'a>(tr: &Tr, sc: Option<&StaffRoleScore>, size: StampSize, dir: Dir) -> Element<'a, M> {
    let Some(sc) = sc else { return dash() };
    let value = text(copy::score(tr, sc.score)).size(if size == StampSize::Lg { theme::TEXT } else { theme::SM }).font(fonts::SEMIBOLD);
    let mut items: Vec<Element<'a, M>> = vec![value.into()];
    if sc.coverage < 1.0 {
        items.push(text("*").size(theme::SM).style(theme::muted).into());
    }
    let number = dir.row(items).align_y(Alignment::Center);
    dir.row([number.into(), grade::stamp(sc.score, size)]).spacing(8).align_y(Alignment::Center).into()
}

/// The score cell with its description on hover (the detail panel and the backroom).
pub fn score_with_tip<'a, M: 'a>(tr: &Tr, sc: Option<&StaffRoleScore>, size: StampSize, dir: Dir) -> Element<'a, M> {
    let cell = score(tr, sc, size, dir);
    match sc {
        Some(sc) => tip(cell, copy::score_title(tr, sc)),
        None => cell,
    }
}

/// An attribute with its description on hover ("Good (12-14)").
pub fn rating_with_tip<'a, M: 'a>(tr: &Tr, r: Option<&StaffRating>, mode: ValueMode, t: &Thresholds) -> Element<'a, M> {
    match r {
        Some(x) => tip(rating(r, mode, t), copy::describe(tr, x)),
        None => dash(),
    }
}

/// `content` with `tip` shown on hover (the website's `title`).
pub fn tip<'a, M: 'a>(content: impl Into<Element<'a, M>>, tip: String) -> Element<'a, M> {
    crate::widgets::tip(content, tip, Position::Bottom)
}

/// `i` at `size` px in the text colour; arrows and chevrons point the reading way when `dir` is
/// right to left (`rtl:-scale-x-100`).
pub fn icon<'a>(i: Icon, size: f32, dir: Dir) -> Svg<'a> {
    icons::directed(i, size, dir).style(icons::ink)
}

/// A button with an icon and a label, styled like `widgets::button::with_icon` (`Size::Md`, or
/// `Size::Sm` when `small`). `icon_after` puts the icon at the reading end.
pub fn icon_button<'a, M: Clone + 'a>(
    i: Icon,
    label: String,
    style: fn(&Theme, iced_button::Status) -> iced_button::Style,
    small: bool,
    icon_after: bool,
    dir: Dir,
) -> iced_button::Button<'a, M> {
    let (h, ts, pad, is) = if small { (32.0, theme::SMALL, 10.0, 14.0) } else { (36.0, theme::SM, 14.0, 16.0) };
    let ic: Element<'a, M> = icon(i, is, dir).into();
    let t: Element<'a, M> = text(label).size(ts).font(fonts::SEMIBOLD).into();
    let items = if icon_after { [t, ic] } else { [ic, t] };
    iced_button(container(dir.row(items).spacing(6).align_y(Alignment::Center)).center_y(Length::Fill)).height(h).padding([0.0, pad]).style(style)
}

/// A square icon-only button, `px` wide.
pub fn icon_only<'a, M: Clone + 'a>(i: Icon, px: f32, icon_px: f32, svg_style: fn(&Theme, iced::widget::svg::Status) -> iced::widget::svg::Style, style: impl Fn(&Theme, iced_button::Status) -> iced_button::Style + 'a, dir: Dir) -> iced_button::Button<'a, M> {
    iced_button(container(icon(i, icon_px, dir).style(svg_style)).center(Length::Fill)).width(px).height(px).padding(0).style(style)
}
