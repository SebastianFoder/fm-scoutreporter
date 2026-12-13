//! The staff detail panel (StaffDetailModal.tsx): the score they were ranked by, every role on a
//! 0-20 bar, then every attribute by group. Shared by the staff list and Best backroom.

use iced::widget::{column, container, scrollable};
use iced::{Alignment, Border, Element, Length, Theme};
use scoutreporter_core::staff::staff_attributes::{STAFF_ATTRIBUTE_GROUPS, STAFF_ATTRIBUTES};
use scoutreporter_core::staff::staff_roles::STAFF_ROLES;

use super::cells::{self, tip};
use super::text::{self as copy, ValueMode};
use crate::ctx::Ctx;
use crate::fonts;
use crate::i18n::{num, s};
use crate::icons::Icon;
use crate::rtl::Dir;
use crate::theme::{self, colors};
use crate::widgets::button::{self, Kind, Size};
use crate::widgets::grade::StampSize;
use crate::widgets::{self, hr, selectable as sel};

/// What staff are ranked by: their best role, the best role for their FM preferred job, or one
/// role (an index into `STAFF_ROLES`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RankBy {
    #[default]
    Best,
    Preferred,
    Role(usize),
}

/// The panel's width.
pub const WIDTH: f32 = 520.0;

/// The panel for member `i`; `close` is sent by its close button.
pub fn view<'a, M: Clone + 'a>(ctx: &'a Ctx, i: usize, rank_by: RankBy, mode: ValueMode, close: M) -> Element<'a, M> {
    let (tr, dir, data) = (&ctx.tr, ctx.dir, &*ctx.data.staff);
    let t = &copy::thresholds(ctx);
    let member = &data.staff[i];
    let scores = data.scores(i);
    // Without a score for what they were ranked by (no weights for their job), the best role.
    let ranked = match rank_by {
        RankBy::Best => None,
        RankBy::Preferred => scores.preferred,
        RankBy::Role(r) => scores.by_role.get(STAFF_ROLES[r].id).copied(),
    };
    let headline = ranked.or(scores.best);
    let headline_label = match (ranked, rank_by) {
        (None, _) => tr.t("staff.bestRole"),
        (Some(_), RankBy::Preferred) => tr.t("staff.preferredJob"),
        _ => tr.t("fm.terms.role"),
    };

    let mut facts: Vec<String> = Vec::new();
    if !member.preferred_job.is_empty() {
        facts.push(tr.f("staff.detail.preferredJob", &[("job", s(member.preferred_job.clone()))]));
    }
    facts.push(if member.club.is_empty() { tr.t("staff.freeAgent") } else { member.club.clone() });
    if !member.personality.is_empty() {
        facts.push(member.personality.clone());
    }
    if let Some(age) = member.age {
        facts.push(tr.f("staff.detail.age", &[("age", num(age))]));
    }
    if !member.nationality.is_empty() {
        facts.push(member.nationality.clone());
    }
    let head = dir
        .row([
            column![sel(widgets::section_title(member.name.clone()).size(20).width(Length::Fill).align_x(dir.text_start())), sel(widgets::para_muted(facts.join(" \u{b7} "), dir))].spacing(4).width(Length::Fill).into(),
            button::icon(Icon::X, Kind::Icon, Size::Sm).on_press(close).into(),
        ])
        .spacing(8)
        .align_y(Alignment::Start);

    let mut body = column![head].spacing(16).padding(20);

    if let Some(h) = headline {
        let mut lines = column![sel(widgets::para_muted(headline_label, dir)), sel(widgets::para(copy::role_name(tr, h.role), dir).font(fonts::SEMIBOLD))].spacing(2).width(Length::Fill);
        if let (Some(r), Some(b)) = (ranked, scores.best)
            && b.role.id != r.role.id
        {
            lines = lines.push(sel(widgets::para_muted(tr.f("staff.detail.bestScore", &[("role", s(copy::role_name(tr, b.role))), ("score", s(copy::score(tr, b.score)))]), dir)));
        }
        if let Some(p) = scores.preferred
            && p.role.id != h.role.id
            && rank_by != RankBy::Preferred
        {
            lines = lines.push(sel(widgets::para_muted(tr.f("staff.detail.preferredScore", &[("role", s(copy::role_name(tr, p.role))), ("score", s(copy::score(tr, p.score)))]), dir)));
        }
        let card = dir.row([lines.into(), cells::score_with_tip(tr, Some(&h), StampSize::Lg, dir)]).spacing(16).align_y(Alignment::Center);
        body = body.push(container(card).padding([10, 14]).width(Length::Fill).style(card_style));
    }

    // Every role, best first, on a 0-20 bar.
    let preferred_id = scores.preferred.map(|p| p.role.id);
    let mut roles = column![sel(widgets::section_title(tr.t("fm.terms.roles")).width(Length::Fill).align_x(dir.text_start()))].spacing(6);
    for r in &scores.all {
        let preferred = preferred_id == Some(r.role.id);
        let mut name_parts: Vec<Element<'a, M>> = vec![sel(widgets::sm(copy::role_name(tr, r.role)).font(if preferred { fonts::SEMIBOLD } else { fonts::REGULAR }).wrapping(iced::widget::text::Wrapping::None))];
        if preferred {
            name_parts.push(sel(widgets::small(tr.t("staff.detail.preferred")).wrapping(iced::widget::text::Wrapping::None)));
        }
        let name = container(dir.row(name_parts).spacing(4).align_y(Alignment::Center)).width(176).clip(true);
        let row = dir.row([tip(name, copy::role_summary(tr, r.role)), bar(r.score, dir), container(cells::score_with_tip(tr, Some(r), StampSize::Sm, dir)).width(96).align_x(dir.end()).into()]).spacing(12).align_y(Alignment::Center);
        roles = roles.push(row);
    }
    roles = roles.push(sel(widgets::para_muted(tr.t("staff.detail.barsNote"), dir).size(theme::TINY)));
    body = body.push(roles);

    // Attributes by group, two per line.
    for g in STAFF_ATTRIBUTE_GROUPS {
        let mut list = column![sel(widgets::section_title(copy::attribute_group(tr, g)).width(Length::Fill).align_x(dir.text_start()))].spacing(4);
        let attrs: Vec<_> = STAFF_ATTRIBUTES.iter().filter(|a| a.group == g).collect();
        for pair in attrs.chunks(2) {
            let cells: Vec<Element<'a, M>> = pair
                .iter()
                .map(|a| {
                    let r = member.attributes[a.key].as_ref();
                    let line = dir.row([sel(widgets::sm(copy::attribute_name(tr, a.key)).width(Length::Fill).align_x(dir.text_start())), cells::rating(r, mode, t)]).spacing(8).align_y(Alignment::Center);
                    let line = column![container(line).padding([4, 0]), hr()];
                    let title = r.map_or_else(|| tr.t("staff.detail.notInExport"), |r| copy::describe(tr, r));
                    container(tip(line, title)).width(Length::Fill).into()
                })
                .chain((pair.len() == 1).then(|| iced::widget::space().width(Length::Fill).into()))
                .collect();
            list = list.push(dir.row(cells).spacing(24));
        }
        body = body.push(list);
    }
    scrollable(body).style(theme::scrollbars).height(Length::Fill).into()
}

/// A 0-20 bar in the first chart colour on the page colour, filling from the reading start.
fn bar<'a, M: 'a>(score: f64, dir: Dir) -> Element<'a, M> {
    let filled = ((score / 20.0).clamp(0.0, 1.0) * 1000.0).round() as u16;
    let fill: Element<'a, M> = container(iced::widget::space()).width(Length::FillPortion(filled.max(1))).height(10).style(|t: &Theme| container::Style {
        background: Some(colors(t).series1.into()),
        border: Border { radius: 2.0.into(), ..Default::default() },
        ..Default::default()
    }).into();
    let rest: Element<'a, M> = iced::widget::space().width(Length::FillPortion((1000 - filled).max(1))).into();
    container(dir.row([fill, rest]))
        .width(Length::Fill)
        .height(10)
        .style(|t: &Theme| container::Style { background: Some(colors(t).paper.into()), border: Border { radius: 2.0.into(), ..Default::default() }, ..Default::default() })
        .into()
}

/// The headline card: `rounded-md border border-line bg-paper`.
fn card_style(t: &Theme) -> container::Style {
    let c = colors(t);
    container::Style { background: Some(c.paper.into()), border: Border { color: c.line, width: 1.0, radius: theme::RADIUS.into() }, ..Default::default() }
}
