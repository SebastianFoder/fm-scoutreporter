//! One hypothetical signing (SquadTrial.tsx), side by side with the squad as it is: where they
//! would start, who drops out, which slots change and the elevens' averages before and after.

use iced::widget::{column, container, text};
use iced::{Alignment, Element, Length, Theme};
use scoutreporter_core::Player;
use scoutreporter_core::best_xi::formations::slot_label;
use scoutreporter_core::scouting::fee::fee_status;
use scoutreporter_core::squad::trial::{AverageChange, SigningTrial};

use super::Message;
use super::bits::{chip, fee_text, spot_badge};
use super::compute::SquadComputed;
use crate::ctx::Ctx;
use crate::i18n::{num, s};
use crate::screens::best_xi::ui::{self, Ico, delta, fixed, ltr};
use crate::widgets::button::{Kind, Size};
use crate::widgets::hr;
use crate::{fonts, icons, theme};

pub fn view<'a>(ctx: &'a Ctx, comp: &'a SquadComputed, player: &'a Player, trial: &'a SigningTrial) -> Element<'a, Message> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let c = ctx.colors();
    let raw = &player.raw;
    let name = |id: &str| comp.name(id).map_or_else(|| tr.t("squad.unknownPlayer"), str::to_string);
    let at = |i: usize| [("spot", s(comp.slots[i].spot.as_str())), ("position", s(ltr(slot_label(comp.slots[i].slot), dir)))];
    let verdict = match (trial.starts_at, trial.covers_at) {
        (Some(i), _) => tr.f("scouting.trial.starts", &at(i)),
        (None, Some(i)) => tr.f("scouting.trial.covers", &at(i)),
        _ => tr.t("scouting.trial.neither"),
    };
    let title = ui::styled(tr.parts("scouting.trial.title", &[("name", s(raw.player.clone()))]), &[("link", fonts::SECTION, theme::SECTION, c.accent)], (fonts::SECTION, theme::SECTION, c.ink), dir);
    let title = dir
        .row([
            ui::icon(Ico::FlaskConical, 16.0).style(icons::accent).into(),
            iced::widget::button(title).padding(0).style(|_: &Theme, _| iced::widget::button::Style::default()).on_press(Message::OpenPlayer(raw.unique_id.clone())).into(),
        ])
        .spacing(6)
        .align_y(Alignment::Center);
    let wage: Element<'a, Message> = match raw.wage.as_deref().filter(|w| !w.is_empty()) {
        Some(w) => text(ltr(w, dir)).size(theme::SMALL).style(theme::muted).into(),
        None => text(tr.t("scouting.trial.unknown")).size(theme::SMALL).style(theme::muted).into(),
    };
    let dot = || -> Element<'a, Message> { text("\u{b7}").size(theme::SMALL).style(theme::muted).into() };
    let muted = |t: String| -> Element<'a, Message> { text(t).size(theme::SMALL).style(theme::muted).into() };
    let info = dir
        .row([
            muted(ltr(&raw.position, dir)),
            dot(),
            muted(tr.f("scouting.trial.age", &[("age", num(raw.age as f64))])),
            dot(),
            muted(tr.t("scouting.trial.fee")),
            fee_text(ctx, fee_status(raw), raw.transfer_value_range.as_deref()),
            dot(),
            muted(tr.t("scouting.trial.wage")),
            wage,
        ])
        .spacing(5)
        .align_y(Alignment::Center)
        .wrap();
    let undo = ui::icon_button(Ico::Undo2, tr.t("scouting.trial.undo"), Kind::Outline, Size::Md, dir).on_press(Message::Undo);
    let head_left = column![title, text(verdict).size(theme::SM).font(fonts::SEMIBOLD).width(Length::Fill).align_x(dir.text_start()), info].spacing(4).width(Length::Fill);
    let head = container(dir.row([head_left.into(), undo.into()]).spacing(12).align_y(Alignment::Start)).padding([12, 16]).width(Length::Fill).style(|t: &Theme| {
        let c = theme::colors(t);
        container::Style { background: Some(theme::mix(c.surface, c.series1, 0.06).into()), ..Default::default() }
    });

    // Averages before and after.
    let avg = |v: Option<f64>| v.map_or_else(|| "\u{2013}".to_string(), |x| fixed(tr, x, 2));
    let line = |label: String, a: &AverageChange| -> Element<'a, Message> {
        let d: Element<'a, Message> = match (a.before, a.after) {
            (Some(b), Some(af)) => delta(tr, af - b, 0.5, theme::SM),
            _ => text("").into(),
        };
        dir.row([
            text(label).size(theme::SM).style(theme::muted).width(Length::Fixed(80.0)).into(),
            text(avg(a.before)).size(theme::SM).width(Length::Fixed(44.0)).into(),
            text(format!("{} {}", dir.forward(), avg(a.after))).size(theme::SM).font(fonts::SEMIBOLD).width(Length::Fixed(64.0)).into(),
            d,
        ])
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    };
    let averages = column![
        text(tr.t("scouting.trial.averages")).size(theme::TINY).style(theme::muted),
        line(tr.t("scouting.trial.firstXi"), &trial.first_average),
        line(tr.t("scouting.trial.secondXi"), &trial.second_average),
    ]
    .spacing(4)
    .width(Length::Fixed(256.0));

    let changes: Element<'a, Message> = if trial.first_xi.is_empty() && trial.second_xi.is_empty() {
        text(tr.t("scouting.trial.noChange")).size(theme::SM).style(theme::muted).into()
    } else {
        let widths = [Length::Fixed(80.0), Length::Fixed(64.0), Length::FillPortion(1), Length::FillPortion(1)];
        let cell = |i: usize, e: Element<'a, Message>| -> Element<'a, Message> { container(e).width(widths[i]).padding([5, 8]).align_x(dir.start()).into() };
        let th = |i: usize, key: &str| cell(i, text(tr.t(key)).size(theme::SMALL).font(fonts::SEMIBOLD).style(theme::muted).into());
        let mut t = column![
            container(dir.row([th(0, "scouting.trial.columns.eleven"), th(1, "scouting.trial.columns.pos"), th(2, "scouting.trial.columns.before"), th(3, "scouting.trial.columns.after")]))
                .style(theme::table_header)
                .width(Length::Fill),
            hr()
        ]
        .width(Length::Fill);
        let rows = trial.first_xi.iter().map(|ch| (ch, 1)).chain(trial.second_xi.iter().map(|ch| (ch, 2)));
        for (ch, xi) in rows {
            let before: Element<'a, Message> = match &ch.before {
                Some(p) => chip(ctx, &name(&p.id), Some(p.score), None, true, vec![]),
                None => text(tr.t("scouting.trial.empty")).size(theme::SM).style(theme::muted).into(),
            };
            let after: Element<'a, Message> = match &ch.after {
                Some(p) => {
                    let mut extra = Vec::new();
                    if p.id == raw.unique_id {
                        extra.push(super::bits::tag(tr.t("scouting.trial.signing"), super::bits::Tone::Positive));
                    }
                    chip(ctx, &name(&p.id), Some(p.score), None, false, extra)
                }
                None => text(tr.t("scouting.trial.empty")).size(theme::SM).style(theme::muted).into(),
            };
            let eleven = tr.t(if xi == 1 { "scouting.trial.firstXi" } else { "scouting.trial.secondXi" });
            t = t.push(dir.row([cell(0, text(eleven).size(theme::SMALL).style(theme::muted).into()), cell(1, spot_badge(comp.slots[ch.index].spot)), cell(2, before), cell(3, after)]).align_y(Alignment::Center)).push(hr());
        }
        t.into()
    };
    let mut right = column![changes].spacing(8).width(Length::Fill);
    if !trial.dropped.is_empty() {
        let names: Vec<String> = trial.dropped.iter().map(|id| name(id)).collect();
        right = right.push(text(tr.f("scouting.trial.dropped", &[("names", s(names.join(", ")))])).size(theme::SMALL).width(Length::Fill).align_x(dir.text_start()));
    }
    let body = container(dir.row([averages.into(), right.into()]).spacing(16).align_y(Alignment::Start)).padding([12, 16]);
    let foot = container(ui::muted_line(tr.t("scouting.trial.footnote"), theme::TINY, dir)).padding([8, 16]);
    container(column![head, hr(), body, hr(), foot])
        .style(|t: &Theme| {
            let c = theme::colors(t);
            container::Style {
                background: Some(c.surface.into()),
                border: iced::Border { color: theme::alpha(c.series1, 0.5), width: 1.0, radius: theme::RADIUS.into() },
                text_color: Some(c.ink),
                ..Default::default()
            }
        })
        .width(Length::Fill)
        .into()
}
