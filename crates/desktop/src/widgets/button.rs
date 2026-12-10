//! Button.tsx: `primary` is the one main action on a screen; `outline` the default secondary;
//! `solid_alt` a quiet filled one; `ghost` and `icon` have no box until hovered; `red` deletes;
//! `link` looks like a text link. Sizes: sm (32px high), md (36px), lg (44px).
//!
//! ```ignore
//! button::outline(tr.t("desktop.home.stored.loadSample"), Size::Md).on_press(Message::LoadSample)
//! button::with_icon(Icon::FolderOpen, label, Kind::Ghost, Size::Md, dir)
//! ```

use iced::widget::{Button, button as iced_button, container, text};
use iced::{Alignment, Element, Length, Theme};

use crate::fonts;
use crate::icons::{self, Icon};
use crate::rtl::Dir;
use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Outline,
    SolidAlt,
    Ghost,
    Red,
    Link,
    Icon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Sm,
    Md,
    Lg,
}

impl Size {
    fn height(self) -> f32 {
        match self {
            Size::Sm => 32.0,
            Size::Md => 36.0,
            Size::Lg => 44.0,
        }
    }

    fn pad_x(self) -> f32 {
        match self {
            Size::Sm => 10.0,
            Size::Md => 14.0,
            Size::Lg => 20.0,
        }
    }

    fn text(self) -> f32 {
        match self {
            Size::Sm => theme::SMALL,
            Size::Md => theme::SM,
            Size::Lg => theme::TEXT,
        }
    }

    fn icon(self) -> f32 {
        match self {
            Size::Lg => 18.0,
            _ => 16.0,
        }
    }
}

type StyleFn = fn(&Theme, iced_button::Status) -> iced_button::Style;

fn style(kind: Kind) -> StyleFn {
    match kind {
        Kind::Primary => theme::button_primary,
        Kind::Outline => theme::button_outline,
        Kind::SolidAlt => theme::button_solid_alt,
        Kind::Ghost => theme::button_ghost,
        Kind::Red => theme::button_red_ghost,
        Kind::Link => theme::button_link,
        Kind::Icon => theme::button_icon,
    }
}

fn icon_style(kind: Kind) -> fn(&Theme, iced::widget::svg::Status) -> iced::widget::svg::Style {
    match kind {
        Kind::Primary => icons::on_accent,
        Kind::Red => icons::red,
        Kind::Link => icons::accent,
        Kind::Icon => icons::muted,
        _ => icons::ink,
    }
}

/// A text button.
pub fn button<'a, M: Clone + 'a>(label: impl Into<String>, kind: Kind, size: Size) -> Button<'a, M> {
    let label = text(label.into()).size(size.text()).font(fonts::SEMIBOLD);
    if kind == Kind::Link {
        return iced_button(label).padding(0).style(style(kind));
    }
    let content = container(label).center_y(Length::Fill);
    iced_button(content).height(size.height()).padding([0.0, size.pad_x()]).style(style(kind))
}

pub fn primary<'a, M: Clone + 'a>(label: impl Into<String>, size: Size) -> Button<'a, M> {
    button(label, Kind::Primary, size)
}

pub fn outline<'a, M: Clone + 'a>(label: impl Into<String>, size: Size) -> Button<'a, M> {
    button(label, Kind::Outline, size)
}

pub fn ghost<'a, M: Clone + 'a>(label: impl Into<String>, size: Size) -> Button<'a, M> {
    button(label, Kind::Ghost, size)
}

/// A text link (`.link`), inline with text.
pub fn link<'a, M: Clone + 'a>(label: impl Into<String>) -> Button<'a, M> {
    button(label, Kind::Link, Size::Md)
}

/// Icon and label (icon at the reading start).
pub fn with_icon<'a, M: Clone + 'a>(icon: Icon, label: impl Into<String>, kind: Kind, size: Size, dir: Dir) -> Button<'a, M> {
    let i: Element<'a, M> = icons::icon(icon, size.icon()).style(icon_style(kind)).into();
    let t: Element<'a, M> = text(label.into()).size(size.text()).font(fonts::SEMIBOLD).into();
    let content = dir.row([i, t]).spacing(6).align_y(Alignment::Center);
    iced_button(container(content).center_y(Length::Fill)).height(size.height()).padding([0.0, size.pad_x()]).style(style(kind))
}

/// Label, then an icon at the reading end. Arrows and chevrons point the reading way.
pub fn with_end_icon<'a, M: Clone + 'a>(label: impl Into<String>, icon: Icon, kind: Kind, size: Size, dir: Dir) -> Button<'a, M> {
    let i: Element<'a, M> = icons::directed(icon, size.icon(), dir).style(icon_style(kind)).into();
    let t: Element<'a, M> = text(label.into()).size(size.text()).font(fonts::SEMIBOLD).into();
    let content = dir.row([t, i]).spacing(6).align_y(Alignment::Center);
    iced_button(container(content).center_y(Length::Fill)).height(size.height()).padding([0.0, size.pad_x()]).style(style(kind))
}

/// A button that goes on to another screen ("Best XI" and an arrow), as the website's
/// `{label} <ArrowRight>`; the arrow points left for right to left.
pub fn onward<'a, M: Clone + 'a>(label: impl Into<String>, kind: Kind, size: Size, dir: Dir) -> Button<'a, M> {
    with_end_icon(label, Icon::ArrowRight, kind, size, dir)
}

/// A square icon-only button. `label` is not shown (iced has no accessible names yet); keep it for
/// the tooltip the caller may add.
pub fn icon<'a, M: Clone + 'a>(icon: Icon, kind: Kind, size: Size) -> Button<'a, M> {
    let s = size.height();
    let i = icons::icon(icon, size.icon()).style(icon_style(kind));
    iced_button(container(i).center(Length::Fill)).width(s).height(s).padding(0).style(style(kind))
}

/// An icon button with a custom style (the star of a stored scan).
pub fn icon_styled<'a, M: Clone + 'a>(
    icon: Icon,
    px: f32,
    box_px: f32,
    icon_style: fn(&Theme, iced::widget::svg::Status) -> iced::widget::svg::Style,
    style: impl Fn(&Theme, iced_button::Status) -> iced_button::Style + 'a,
) -> Button<'a, M> {
    let i = icons::icon(icon, px).style(icon_style);
    iced_button(container(i).center(Length::Fill)).width(box_px).height(box_px).padding(0).style(style)
}

/// Lay buttons out in a row with the website's gap.
pub fn group<'a, M: 'a>(buttons: Vec<Element<'a, M>>, dir: Dir) -> Element<'a, M> {
    dir.row(buttons).spacing(8).align_y(Alignment::Center).into()
}
