//! The squad page's small pieces (SquadBits.tsx): position badge, player chip, tag, fee text, and
//! rich messages with their own tag styles.

use iced::widget::{container, text};
use iced::{Alignment, Border, Color, Element, Length, Theme};
use scoutreporter_core::best_xi::formations::{FormationSpot, slot_label};
use scoutreporter_core::scouting::fee::FeeStatus;

use crate::ctx::Ctx;
use crate::screens::best_xi::ui;
use crate::theme::{self, alpha, colors};
use crate::fonts;

/// FM's code for a spot (DCL, AMR, ...) in a small box, with the export position as tooltip.
pub fn spot_badge<'a, M: 'a>(spot: FormationSpot) -> Element<'a, M> {
    ui::tip(badge(spot.as_str().to_string(), false), slot_label(spot.slot()).to_string())
}

/// The badges are at least 3rem wide (`min-w-[3rem]`), so rows with DC and DMCL line up.
const BADGE_MIN: f32 = 48.0;

/// A box like the spot badge with any text ("Squad" for findings about the whole squad).
pub fn badge<'a, M: 'a>(label: String, muted: bool) -> Element<'a, M> {
    // iced has no minimum width: the label's width is estimated (11 px semibold; wide for CJK).
    let width = label.chars().map(|c| if c >= '\u{1100}' { 11.5 } else { 6.6 }).sum::<f32>() + 14.0;
    let t = text(label).size(if muted { 11.0 } else { theme::TINY }).font(if muted { fonts::SEMIBOLD } else { fonts::BOLD }).wrapping(text::Wrapping::None);
    let t = if muted { t.style(theme::muted) } else { t };
    container(t)
        .height(24)
        .width(width.max(BADGE_MIN))
        .padding([0, 6])
        .center_x(Length::Fixed(width.max(BADGE_MIN)))
        .center_y(24)
        .style(|th: &Theme| {
            let c = colors(th);
            container::Style { background: Some(c.paper.into()), border: Border { color: c.line, width: 1.0, radius: 3.0.into() }, ..Default::default() }
        })
        .into()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Red,
    Gold,
    Positive,
}

/// A small label on a light tint, after a name.
pub fn tag<'a, M: 'a>(label: String, tone: Tone) -> Element<'a, M> {
    container(text(label).size(11.0).font(fonts::SEMIBOLD))
        .padding([1, 6])
        .style(move |th: &Theme| {
            let c = colors(th);
            let (bg, line, ink) = match tone {
                Tone::Neutral => (c.paper, c.line, c.muted),
                Tone::Red => (alpha(c.red.fill, 0.12), Color::TRANSPARENT, c.ink),
                Tone::Gold => (alpha(c.gold.fill, 0.15), Color::TRANSPARENT, c.ink),
                Tone::Positive => (alpha(c.positive, 0.12), Color::TRANSPARENT, c.ink),
            };
            container::Style { background: Some(bg.into()), border: Border { color: line, width: 1.0, radius: 3.0.into() }, text_color: Some(ink), ..Default::default() }
        })
        .into()
}

/// A player with grade stamp and score (the unit of evidence): stamp, name, score, age, tags.
pub fn chip<'a, M: 'a>(ctx: &Ctx, name: &str, score: Option<f64>, age: Option<u16>, muted: bool, extra: Vec<Element<'a, M>>) -> Element<'a, M> {
    let tr = &ctx.tr;
    let mut items: Vec<Element<'a, M>> = Vec::new();
    if let Some(sc) = score {
        items.push(ui::stamp_tip(tr, sc, Some(name)));
    }
    let n = text(name.to_string()).size(theme::SM).font(fonts::SEMIBOLD);
    items.push(if muted { n.style(theme::muted).into() } else { n.into() });
    if let Some(sc) = score {
        items.push(text(tr.fixed(sc, 1)).size(theme::SMALL).style(theme::muted).into());
    }
    if let Some(a) = age {
        items.push(text(tr.f("squad.ageShort", &[("age", crate::i18n::num(a as f64))])).size(theme::TINY).style(theme::muted).into());
    }
    items.extend(extra);
    ctx.dir.row(items).spacing(6).align_y(Alignment::Center).into()
}

/// A fee as the source gives it (FeeText.tsx).
pub fn fee_text<'a, M: 'a>(ctx: &Ctx, fee: FeeStatus, range: Option<&str>) -> Element<'a, M> {
    let tr = &ctx.tr;
    match fee {
        FeeStatus::Free => ui::tip(text(tr.t("scouting.fee.free")).size(theme::SMALL).font(fonts::SEMIBOLD).style(theme::positive_text), tr.t("scouting.fee.freeTitle")),
        FeeStatus::Unknown => ui::tip(text(tr.t("scouting.fee.unknown")).size(theme::SMALL).style(theme::muted), tr.t("scouting.fee.unknownTitle")),
        _ => text(ui::ltr(range.unwrap_or(""), ctx.dir)).size(theme::SMALL).style(theme::muted).into(),
    }
}

pub use crate::screens::best_xi::ui::{TagStyle, styled};
