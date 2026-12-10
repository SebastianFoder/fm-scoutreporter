//! Small pieces Best XI and Squad analysis share: icons, left-to-right runs, number and money formatting, labelled fields, checkboxes with a hint, panel headers.

use iced::widget::svg::Svg;
use iced::widget::text::Span;
use iced::widget::{rich_text, span};
use iced::widget::{Button, button as iced_button, checkbox, column, container, text};
use iced::{Alignment, Color, Element, Font, Length, Padding};
use scoutreporter_core::best_xi::money::format_money;
use scoutreporter_i18n::Part;

use crate::ctx::Ctx;
use crate::fonts;
use crate::i18n::Tr;
use crate::icons::{self, Icon};
use crate::rtl::Dir;
use crate::theme;
use crate::widgets::button::{Kind, Size};

/// Tailwind's `lg` and `xl` breakpoints, compared with the window's width as the website's media
/// queries do: from `LG` the setup stands beside the results, from `XL` the pitch beside its table.
pub const LG: f32 = 1024.0;
pub const XL: f32 = 1280.0;
/// The setup column from `LG` (20rem).
pub const SETUP_W: f32 = 320.0;

/// An icon at `size` px, in the text colour until styled (`.style(icons::muted)`).
pub fn icon<'a>(i: Icon, size: f32) -> Svg<'a> {
    icons::icon(i, size)
}

/// A direction arrow: mirrored for right to left, as `rtl:-scale-x-100` does.
pub fn arrow<'a>(size: f32, dir: Dir) -> Svg<'a> {
    icon(if dir.rtl { Icon::ArrowLeft } else { Icon::ArrowRight }, size).style(icons::muted)
}

fn button_style(kind: Kind) -> fn(&iced::Theme, iced_button::Status) -> iced_button::Style {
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

fn icon_tint(kind: Kind) -> fn(&iced::Theme, iced::widget::svg::Status) -> iced::widget::svg::Style {
    match kind {
        Kind::Primary => icons::on_accent,
        Kind::Red => icons::red,
        Kind::Link => icons::accent,
        Kind::Icon => icons::muted,
        _ => icons::ink,
    }
}

fn size_px(size: Size) -> (f32, f32, f32, f32) {
    // height, horizontal padding, text, icon
    match size {
        Size::Sm => (32.0, 10.0, theme::SMALL, 14.0),
        Size::Md => (36.0, 14.0, theme::SM, 16.0),
        Size::Lg => (44.0, 20.0, theme::TEXT, 18.0),
    }
}

/// Icon and label, icon at the reading start (`widgets::button::with_icon` with these icons).
pub fn icon_button<'a, M: Clone + 'a>(i: Icon, label: impl Into<String>, kind: Kind, size: Size, dir: Dir) -> Button<'a, M> {
    let (h, px, ts, is) = size_px(size);
    let ic: Element<'a, M> = icon(i, is).style(icon_tint(kind)).into();
    let t: Element<'a, M> = text(label.into()).size(ts).font(fonts::SEMIBOLD).into();
    iced_button(container(dir.row([ic, t]).spacing(6).align_y(Alignment::Center)).center_y(Length::Fill))
        .height(h)
        .padding([0.0, px])
        .style(button_style(kind))
}

/// A square icon-only button.
pub fn icon_only<'a, M: Clone + 'a>(i: Icon, kind: Kind, size: Size) -> Button<'a, M> {
    let (h, _, _, is) = size_px(size);
    iced_button(container(icon(i, is).style(icon_tint(kind))).center(Length::Fill)).width(h).height(h).padding(0).style(button_style(kind))
}

/// A player's name that opens them (`PlayerLink`): semibold ink, accent on hover.
pub fn name_link<'a, M: Clone + 'a>(name: String, size: f32, on: M) -> Button<'a, M> {
    let t = text(name).size(size).font(fonts::SEMIBOLD).wrapping(text::Wrapping::None);
    iced_button(t)
        .padding(0)
        .style(|t: &iced::Theme, status| {
            let c = theme::colors(t);
            let hover = matches!(status, iced_button::Status::Hovered | iced_button::Status::Pressed);
            iced_button::Style { background: None, text_color: if hover { c.accent } else { c.ink }, ..Default::default() }
        })
        .on_press(on)
}

/// A segmented control that fills the width (`SegmentedControl` with `w-full`); `None` as the
/// message disables an option.
pub fn segmented_fill<'a, T: Copy + PartialEq, M: Clone + 'a>(options: Vec<(T, String, Option<M>)>, selected: T, size: f32, dir: Dir) -> Element<'a, M> {
    let items: Vec<Element<'a, M>> = options
        .into_iter()
        .map(|(v, label, on)| {
            let active = v == selected;
            let t = text(label).size(size).font(if active { fonts::SEMIBOLD } else { fonts::REGULAR });
            let mut b = iced_button(container(t).center(Length::Fill)).height(32).width(Length::Fill).padding([0, 8]).style(theme::segment(active));
            if let Some(m) = on {
                b = b.on_press(m);
            }
            b.into()
        })
        .collect();
    container(dir.row(items).width(Length::Fill))
        .style(|t: &iced::Theme| container::Style {
            border: iced::Border { color: theme::colors(t).line, width: 1.0, radius: theme::RADIUS.into() },
            ..Default::default()
        })
        .padding(1)
        .clip(true)
        .width(Length::Fill)
        .into()
}

/// A table header's label (`.data-table thead th`): condensed, muted, one line, as the shared table's.
pub fn th<'a>(label: String) -> iced::widget::Text<'a> {
    text(label).size(crate::widgets::table::HEADER_TEXT).font(fonts::SECTION).style(theme::muted).wrapping(text::Wrapping::None)
}

/// A hover title under `content` (`widgets::tip`, the app's one tooltip).
pub fn tip<'a, M: 'a>(content: impl Into<Element<'a, M>>, label: String) -> Element<'a, M> {
    crate::widgets::tip(content, label, iced::widget::tooltip::Position::Bottom)
}

/// A grade stamp with its title (GradeStamp.tsx): "Label: grade A (15.2 on the 1-20 scale)".
pub fn stamp_tip<'a, M: 'a>(tr: &Tr, score: f64, label: Option<&str>) -> Element<'a, M> {
    use crate::i18n::s;
    let grade = scoutreporter_core::grades::grade_for(score).grade;
    let title = match label {
        Some(l) => tr.f("common.grade.titleWithLabel", &[("label", s(l)), ("grade", s(grade)), ("score", s(tr.fixed(score, 1)))]),
        None => tr.f("common.grade.title", &[("grade", s(grade)), ("score", s(tr.fixed(score, 1)))]),
    };
    tip(crate::widgets::grade::stamp(score, crate::widgets::grade::StampSize::Sm), title)
}

/// `text` as an isolated left-to-right run inside right-to-left text (`ltr()` in Ltr.tsx): FM
/// position codes and amounts keep their order.
pub fn ltr(s: &str, dir: Dir) -> String {
    if dir.rtl && !s.is_empty() { format!("\u{2066}{s}\u{2069}") } else { s.to_string() }
}

/// A score with a fixed number of decimals in the language ("14.3", "14,3").
pub fn fixed(tr: &Tr, v: f64, digits: u8) -> String {
    tr.fixed(v, digits)
}

/// An amount the way FM shortens it, with the language's decimal separator.
pub fn money(ctx: &Ctx, n: f64, currency: &str) -> String {
    format_money(n, currency, Some(ctx.tr.locale().intl_tag()))
}

/// A score difference ("+1.2", "−0.4"): red at or past `warn_at` below zero, green above.
pub fn delta<'a, M: 'a>(tr: &Tr, value: f64, warn_at: f64, size: f32) -> Element<'a, M> {
    let r = (value * 10.0).round() / 10.0;
    // A text of its own, so the sign stays in front of the number also in Arabic.
    let s = if r >= 0.0 { format!("+{}", tr.fixed(r, 1)) } else { format!("\u{2212}{}", tr.fixed(-r, 1)) };
    let t = text(s).size(size);
    if r > 0.0 {
        t.style(theme::positive_text).into()
    } else if r <= -warn_at {
        t.font(fonts::SEMIBOLD).style(theme::red_text).into()
    } else {
        t.style(theme::muted).into()
    }
}

/// A 13px muted label over a control (`flex flex-col gap-1 text-[13px] text-muted`).
pub fn labelled<'a, M: 'a>(label: String, control: impl Into<Element<'a, M>>, dir: Dir) -> Element<'a, M> {
    column![text(label).size(theme::SMALL).style(theme::muted).width(Length::Fill).align_x(dir.text_start()), control.into()].spacing(4).width(Length::Fill).into()
}

/// A checkbox with its label and a muted hint under it.
pub fn check<'a, M: Clone + 'a>(checked: bool, label: String, hint: String, on: impl Fn(bool) -> M + 'a, dir: Dir) -> Element<'a, M> {
    let b = checkbox(checked).size(16).style(theme::check).on_toggle(on);
    let words = column![
        text(label).size(theme::SM).width(Length::Fill).align_x(dir.text_start()),
        text(hint).size(theme::TINY).style(theme::muted).width(Length::Fill).align_x(dir.text_start()),
    ]
    .spacing(2)
    .width(Length::Fill);
    dir.row([container(b).padding(Padding { top: 2.0, ..Padding::ZERO }).into(), words.into()]).spacing(8).align_y(Alignment::Start).into()
}

/// A panel's header: a section title, an optional line under it, and an optional action at the end.
pub fn panel_head<'a, M: 'a>(title: String, below: Vec<Element<'a, M>>, action: Option<Element<'a, M>>, dir: Dir) -> Element<'a, M> {
    let mut col = column![crate::widgets::section_title(title).width(Length::Fill).align_x(dir.text_start())].spacing(2).width(Length::Fill);
    for b in below {
        col = col.push(b);
    }
    let content: Element<'a, M> = match action {
        Some(a) => dir.row([col.into(), a]).spacing(8).align_y(Alignment::Center).into(),
        None => col.into(),
    };
    column![container(content).padding([12, 16]).width(Length::Fill), crate::widgets::hr()].into()
}

/// A muted paragraph at the reading start (13px).
pub fn muted_line<'a, M: 'a>(s: String, size: f32, dir: Dir) -> Element<'a, M> {
    text(s).size(size).style(theme::muted).width(Length::Fill).align_x(dir.text_start()).into()
}

/// The last word of a name ("Harry Kane" to "Kane").
pub fn last_name(name: &str) -> &str {
    name.split_whitespace().last().unwrap_or(name)
}

/// How a message's tag looks: (tag, font, size, colour); text outside tags is `base`.
pub type TagStyle = (&'static str, Font, f32, Color);

/// A rich message as one line of spans, each tag styled by `tags`.
pub fn styled<'a, M: Clone + 'static>(parts: Vec<Part>, tags: &[TagStyle], base: (Font, f32, Color), dir: Dir) -> Element<'a, M> {
    fn push<M: Clone>(out: &mut Vec<Span<'static, M, Font>>, part: &Part, style: (Font, f32, Color), tags: &[TagStyle]) {
        match part {
            Part::Text(t) => out.push(span(t.clone()).font(style.0).size(style.1).color(style.2)),
            Part::Tag(name, children) => {
                let s = tags.iter().find(|(n, ..)| n == name).map(|(_, f, sz, c)| (*f, *sz, *c)).unwrap_or(style);
                for ch in children {
                    push(out, ch, s, tags);
                }
            }
        }
    }
    let mut spans: Vec<Span<'static, M, Font>> = Vec::new();
    for p in &parts {
        push(&mut spans, p, base, tags);
    }
    rich_text(spans).align_x(dir.text_start()).into()
}
