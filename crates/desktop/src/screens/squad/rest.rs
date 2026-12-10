//! Rest of the squad (SquadRest.tsx): everyone in neither eleven, grouped (prospects, developing,
//! surplus, no position here, unavailable), at the position where they come closest to the
//! starter. A scan has no squad-only columns, so coach rating, squad status, happiness and time
//! missed are not shown (as in the Electron app).

use std::collections::HashSet;

use iced::widget::{column, container, text};
use iced::{Alignment, Element, Length};
use scoutreporter_core::squad::analysis::{MemberStatus, SquadMember};

use super::Message;
use super::bits::{Tone, spot_badge, tag};
use super::compute::SquadComputed;
use crate::ctx::Ctx;
use crate::i18n::num;
use crate::screens::best_xi::ui::{self, delta, fixed, ltr};
use crate::widgets::{button, hr, panel};
use crate::{fonts, theme};

/// Rows shown before a long group folds.
const FOLD_AT: usize = 6;

const GROUPS: [(&str, &[MemberStatus]); 5] = [
    ("prospect", &[MemberStatus::Prospect]),
    ("young", &[MemberStatus::Young]),
    ("surplus", &[MemberStatus::Surplus]),
    ("no-fit", &[MemberStatus::NoFit]),
    ("away", &[MemberStatus::Injured, MemberStatus::Loan]),
];

pub fn view<'a>(ctx: &'a Ctx, comp: &'a SquadComputed, open: &'a HashSet<&'static str>, show_potential: bool) -> Option<Element<'a, Message>> {
    let rest = &comp.analysis.rest;
    if rest.is_empty() {
        return None;
    }
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let mut widths = vec![Length::FillPortion(4), Length::Fixed(84.0), Length::Fixed(96.0), Length::Fixed(84.0)];
    if show_potential {
        widths.push(Length::Fixed(96.0));
    }
    widths.push(Length::FillPortion(2));
    let n = widths.len();
    let cell = |i: usize, e: Element<'a, Message>| -> Element<'a, Message> {
        container(e).width(widths[i]).padding([6, 12]).align_x(if i == 3 { dir.end() } else { dir.start() }).into()
    };
    let th = |i: usize, label: String, title: Option<String>| -> Element<'a, Message> {
        let t: Element<'a, Message> = text(label).size(theme::SMALL).font(fonts::SEMIBOLD).style(theme::muted).into();
        cell(i, match title {
            Some(tt) => ui::tip(t, tt),
            None => t,
        })
    };
    let mut head = vec![
        th(0, tr.t("fm.terms.player"), None),
        th(1, tr.t("squad.rest.columns.bestFit"), None),
        th(2, tr.t("squad.rest.columns.score"), None),
        th(3, tr.t("squad.rest.columns.vsStarter"), Some(tr.t("squad.rest.columns.vsStarterTitle"))),
    ];
    if show_potential {
        head.push(th(4, tr.t("fm.terms.potential"), Some(tr.t("squad.rest.columns.potentialTitle"))));
    }
    head.push(th(n - 1, tr.t("fm.terms.contract"), None));
    let mut table = column![container(dir.row(head)).style(theme::table_header).width(Length::Fill), hr()].width(Length::Fill);

    for (id, statuses) in GROUPS {
        let members: Vec<&SquadMember> = rest.iter().filter(|m| statuses.contains(&m.status)).collect();
        if members.is_empty() {
            continue;
        }
        let long = members.len() > FOLD_AT + 2;
        let folded = long && !open.contains(id);
        let group_head = dir
            .row([
                crate::widgets::section_title(tr.t(&format!("squad.rest.groups.{id}.title"))).into(),
                text(tr.int(members.len() as f64)).size(theme::SMALL).font(fonts::SEMIBOLD).style(theme::muted).into(),
                text(tr.t(&format!("squad.rest.groups.{id}.blurb"))).size(theme::TINY).style(theme::muted).into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center);
        table = table
            .push(container(group_head).padding([6, 12]).width(Length::Fill).style(|t: &iced::Theme| iced::widget::container::Style { background: Some(theme::colors(t).paper.into()), ..Default::default() }))
            .push(hr());
        for m in members.iter().take(if folded { FOLD_AT } else { members.len() }) {
            table = table.push(member_row(ctx, comp, m, show_potential, &cell, n)).push(hr());
        }
        if long {
            let label = if folded { tr.f("squad.rest.showAll", &[("count", num(members.len() as f64))]) } else { tr.t("squad.rest.showFewer") };
            table = table.push(container(button::link(label).on_press(Message::ToggleGroup(id))).padding([6, 12]).width(Length::Fill).align_x(dir.start())).push(hr());
        }
    }
    let intro = ui::muted_line(tr.f("squad.rest.intro", &[("count", num(rest.len() as f64))]), theme::SM, dir);
    Some(panel(column![ui::panel_head(tr.t("squad.rest.title"), vec![intro], None, dir), table]).into())
}

fn member_row<'a>(ctx: &'a Ctx, comp: &'a SquadComputed, m: &'a SquadMember, show_potential: bool, cell: &impl Fn(usize, Element<'a, Message>) -> Element<'a, Message>, n: usize) -> Element<'a, Message> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let raw = comp.squad_player(&m.id).map(|p| &p.raw);
    let spot = m.index.map(|i| comp.slots[i].spot);
    let dash = || -> Element<'a, Message> { text("\u{2013}").size(theme::SM).style(theme::muted).into() };
    let mut name_line: Vec<Element<'a, Message>> = vec![
        text(raw.map_or_else(String::new, |r| r.player.clone())).size(theme::SM).font(fonts::SEMIBOLD).into(),
        text(tr.f("squad.ageShort", &[("age", num(m.age as f64))])).size(theme::TINY).style(theme::muted).into(),
    ];
    match m.status {
        MemberStatus::Injured => name_line.push(tag(tr.t("squad.injured"), Tone::Red)),
        MemberStatus::Loan => name_line.push(tag(tr.t("squad.rest.onLoan"), Tone::Gold)),
        _ => {}
    }
    let who = column![
        dir.row(name_line).spacing(6).align_y(Alignment::Center),
        text(ltr(raw.map_or("", |r| r.position.as_str()), dir)).size(theme::TINY).style(theme::muted)
    ]
    .spacing(1);
    let score: Element<'a, Message> = match m.score {
        Some(sc) => {
            let label = spot.map_or_else(|| tr.t("squad.rest.score"), |sp| tr.f("squad.rest.scoreAt", &[("spot", crate::i18n::s(sp.as_str()))]));
            dir.row([ui::stamp_tip(tr, sc, Some(&label)), text(fixed(tr, sc, 1)).size(theme::SM).into()]).spacing(6).align_y(Alignment::Center).into()
        }
        None => dash(),
    };
    let mut cells = vec![
        cell(0, who.into()),
        cell(1, spot.map_or_else(dash, spot_badge)),
        cell(2, score),
        cell(3, m.gap.map_or_else(dash, |g| delta(tr, g, 99.0, theme::SM))),
    ];
    if show_potential {
        let pot: Element<'a, Message> = match m.potential {
            Some(p) => {
                let t = text(fixed(tr, p, 1)).size(theme::SM);
                let t = if m.status == MemberStatus::Prospect { t.font(fonts::SEMIBOLD).style(theme::positive_text) } else { t };
                dir.row([ui::stamp_tip(tr, p, Some(&tr.t("squad.rest.atFullPotential"))), t.into()]).spacing(6).align_y(Alignment::Center).into()
            }
            None => dash(),
        };
        cells.push(cell(4, pot));
    }
    let expires = raw.map(|r| r.expires.clone()).filter(|e| !e.is_empty() && e != "N/A").unwrap_or_else(|| "\u{2013}".into());
    cells.push(cell(n - 1, text(expires).size(theme::SMALL).style(theme::muted).into()));
    dir.row(cells).align_y(Alignment::Center).into()
}
