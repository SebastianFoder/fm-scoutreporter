//! Depth chart (DepthChart.tsx): every position's starter, cover from the second eleven, the drop
//! between them, and who else can play there.

use iced::widget::{column, container, text};
use iced::{Alignment, Element, Length};
use scoutreporter_core::squad::analysis::{DROP_OFF_GAP, Pick};

use super::Message;
use super::bits::{chip, spot_badge};
use super::compute::SquadComputed;
use crate::ctx::Ctx;
use crate::i18n::{num, s};
use crate::screens::best_xi::profiles::role_name;
use crate::screens::best_xi::ui::{self, delta, fixed, last_name};
use crate::widgets::{hr, panel};
use crate::{fonts, theme};

pub fn view<'a>(ctx: &'a Ctx, comp: &'a SquadComputed) -> Element<'a, Message> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let name = |id: &str| comp.name(id).map_or_else(|| tr.t("squad.unknownPlayer"), str::to_string);
    let widths = [Length::Fixed(140.0), Length::FillPortion(3), Length::FillPortion(3), Length::Fixed(56.0), Length::FillPortion(4)];
    let cell = |i: usize, e: Element<'a, Message>| -> Element<'a, Message> {
        container(e).width(widths[i]).padding([8, 12]).align_x(if i == 3 { dir.end() } else { dir.start() }).into()
    };
    let th = |i: usize, key: &str, title: Option<&str>| -> Element<'a, Message> {
        let t: Element<'a, Message> = text(tr.t(key)).size(theme::SMALL).font(fonts::SEMIBOLD).style(theme::muted).into();
        cell(i, match title {
            Some(k) => ui::tip(t, tr.t(k)),
            None => t,
        })
    };
    let header = dir.row([
        th(0, "squad.depth.columns.pos", None),
        th(1, "squad.depth.columns.starter", None),
        th(2, "squad.depth.columns.cover", None),
        th(3, "squad.depth.columns.drop", Some("squad.depth.columns.dropTitle")),
        th(4, "squad.depth.columns.alsoPlays", Some("squad.depth.columns.alsoPlaysTitle")),
    ]);
    let who = |p: Option<&'a Pick>| -> Element<'a, Message> {
        match p {
            Some(p) => chip(ctx, &name(&p.id), Some(p.score), Some(comp.age(&p.id)), false, vec![]),
            None => text(tr.t("squad.nobody")).size(theme::SMALL).font(fonts::SEMIBOLD).style(theme::red_text).into(),
        }
    };
    let mut table = column![container(header).style(theme::table_header).width(Length::Fill), hr()].width(Length::Fill);
    for (i, r) in comp.analysis.slots.iter().enumerate() {
        let pos = column![spot_badge(comp.slots[i].spot), text(role_name(tr, &comp.roles[i])).size(theme::TINY).style(theme::muted)].spacing(4);
        let drop: Element<'a, Message> = match (&r.starter, &r.backup) {
            (Some(a), Some(b)) => delta(tr, b.score - a.score, DROP_OFF_GAP, theme::SM),
            _ => text("\u{2013}").size(theme::SM).style(theme::muted).into(),
        };
        let others: Element<'a, Message> = if r.others.is_empty() {
            text(tr.t("squad.nobody")).size(theme::SMALL).style(theme::muted).into()
        } else {
            let mut items: Vec<Element<'a, Message>> = r
                .others
                .iter()
                .take(4)
                .map(|o| {
                    let xi = match o.xi {
                        Some(1) => "first",
                        Some(2) => "second",
                        _ => "none",
                    };
                    let mut parts: Vec<Element<'a, Message>> = vec![
                        text(last_name(&name(&o.pick.id)).to_string()).size(theme::TINY).font(fonts::SEMIBOLD).into(),
                        text(fixed(tr, o.pick.score, 1)).size(theme::TINY).into(),
                    ];
                    match o.xi {
                        Some(1) => parts.push(text(tr.t("squad.depth.firstBadge")).size(10.0).font(fonts::BOLD).into()),
                        Some(2) => parts.push(text(tr.t("squad.depth.secondBadge")).size(10.0).font(fonts::BOLD).into()),
                        _ => {}
                    }
                    let in_xi = o.xi.is_some();
                    let pill = container(dir.row(parts).spacing(4).align_y(Alignment::Center)).padding([2, 6]).style(move |t: &iced::Theme| {
                        let c = theme::colors(t);
                        iced::widget::container::Style {
                            background: if in_xi { None } else { Some(c.surface.into()) },
                            border: iced::Border { color: c.line, width: 1.0, radius: 3.0.into() },
                            text_color: Some(if in_xi { c.muted } else { c.ink }),
                            ..Default::default()
                        }
                    });
                    ui::tip(pill, tr.f("squad.depth.otherTitle", &[("name", s(name(&o.pick.id))), ("score", s(fixed(tr, o.pick.score, 1))), ("xi", s(xi))]))
                })
                .collect();
            if r.others.len() > 4 {
                items.push(text(tr.f("squad.depth.more", &[("count", num((r.others.len() - 4) as f64))])).size(theme::TINY).style(theme::muted).into());
            }
            dir.row(items).spacing(4).align_y(Alignment::Center).wrap().into()
        };
        let row = dir
            .row([
                cell(0, pos.into()),
                cell(1, who(r.starter.as_ref())),
                cell(2, who(r.backup.as_ref())),
                cell(3, drop),
                cell(4, others),
            ])
            .align_y(Alignment::Start);
        table = table.push(row).push(hr());
    }
    let intro = ui::muted_line(tr.f("squad.depth.intro", &[("potential", s(if comp.potential_basis { "yes" } else { "no" }))]), theme::SM, dir);
    panel(column![ui::panel_head(tr.t("squad.depth.title"), vec![intro], None, dir), table]).into()
}
