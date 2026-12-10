//! Cells shared by the staff screens (port of StaffCells.tsx): the rating cell on its colour band,
//! the score cell with its grade stamp, and the few Lucide icons only these screens use.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::LazyLock;

use iced::advanced::text::Paragraph as _;
use iced::widget::svg::{Handle, Svg};
use iced::widget::tooltip::Position;
use iced::widget::{button as iced_button, container, text};
use iced::{Alignment, Border, Element, Font, Length, Pixels, Size, Theme};
use scoutreporter_core::settings::{AttributeBand, Thresholds, band_for_value};
use scoutreporter_core::staff::staff_attributes::StaffRating;
use scoutreporter_core::staff::staff_roles::StaffRoleScore;

use super::text::{self as copy, ValueMode};
use crate::fonts;
use crate::i18n::Tr;
use crate::icons;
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

/// The width of `s` on one line in `font` at `size` px (column widths), remembered per text.
pub fn text_width(s: &str, font: Font, size: f32) -> f32 {
    thread_local! {
        static WIDTHS: RefCell<HashMap<(String, Font, u32), f32>> = RefCell::new(HashMap::new());
    }
    WIDTHS.with(|w| {
        let key = (s.to_string(), font, size.to_bits());
        if let Some(&v) = w.borrow().get(&key) {
            return v;
        }
        let p = iced::advanced::graphics::text::Paragraph::with_text(iced::advanced::Text {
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
        let v = p.min_width().ceil();
        w.borrow_mut().insert(key, v);
        v
    })
}

/// The width of an attribute chip with `label` (`.attr`: at least 28 px, 5 px each side).
pub fn chip_width(label: &str) -> f32 {
    (text_width(label, fonts::SEMIBOLD, theme::SMALL) + 10.0).max(28.0)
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

/// The Lucide icons only the staff screens use.
// MERGE: move into icons.rs if another workstream adds the same icons there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaffIcon {
    ArrowLeft,
    ArrowRight,
    Lock,
    LockOpen,
    Minus,
    Plus,
    RotateCcw,
    ChevronLeft,
    ChevronRight,
}

const ALL: [StaffIcon; 9] = [
    StaffIcon::ArrowLeft,
    StaffIcon::ArrowRight,
    StaffIcon::Lock,
    StaffIcon::LockOpen,
    StaffIcon::Minus,
    StaffIcon::Plus,
    StaffIcon::RotateCcw,
    StaffIcon::ChevronLeft,
    StaffIcon::ChevronRight,
];

fn body(i: StaffIcon) -> &'static str {
    match i {
        StaffIcon::ArrowLeft => r#"<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>"#,
        StaffIcon::ArrowRight => r#"<path d="M5 12h14"/><path d="m12 5 7 7-7 7"/>"#,
        StaffIcon::Lock => r#"<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#,
        StaffIcon::LockOpen => r#"<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 9.9-1"/>"#,
        StaffIcon::Minus => r#"<path d="M5 12h14"/>"#,
        StaffIcon::Plus => r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#,
        StaffIcon::RotateCcw => r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>"#,
        StaffIcon::ChevronLeft => r#"<path d="m15 18-6-6 6-6"/>"#,
        StaffIcon::ChevronRight => r#"<path d="m9 18 6-6-6-6"/>"#,
    }
}

static HANDLES: LazyLock<Vec<Handle>> = LazyLock::new(|| {
    ALL.iter()
        .map(|&i| {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
                body(i)
            );
            Handle::from_memory(svg.into_bytes())
        })
        .collect()
});

/// The icon at `size` px in the text colour; arrows and chevrons point the reading way when `dir`
/// is right to left (`rtl:-scale-x-100`).
pub fn icon<'a>(i: StaffIcon, size: f32, dir: Dir) -> Svg<'a> {
    let i = match (i, dir.rtl) {
        (StaffIcon::ArrowLeft, true) => StaffIcon::ArrowRight,
        (StaffIcon::ArrowRight, true) => StaffIcon::ArrowLeft,
        (StaffIcon::ChevronLeft, true) => StaffIcon::ChevronRight,
        (StaffIcon::ChevronRight, true) => StaffIcon::ChevronLeft,
        (i, _) => i,
    };
    let h = HANDLES[ALL.iter().position(|&x| x == i).unwrap_or(0)].clone();
    Svg::new(h).width(size).height(size).style(icons::ink)
}

/// A button with an icon and a label, styled like `widgets::button::with_icon` (`Size::Md`, or
/// `Size::Sm` when `small`). `icon_after` puts the icon at the reading end.
pub fn icon_button<'a, M: Clone + 'a>(
    i: StaffIcon,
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
pub fn icon_only<'a, M: Clone + 'a>(i: StaffIcon, px: f32, icon_px: f32, svg_style: fn(&Theme, iced::widget::svg::Status) -> iced::widget::svg::Style, style: impl Fn(&Theme, iced_button::Status) -> iced_button::Style + 'a, dir: Dir) -> iced_button::Button<'a, M> {
    iced_button(container(icon(i, icon_px, dir).style(svg_style)).center(Length::Fill)).width(px).height(px).padding(0).style(style)
}
