//! Upgrades from the scouting dataset (SquadUpgrades.tsx): scan players outside the squad who would
//! beat the weakest starter at each position, with Find targets, Compare and Try in squad.

use iced::widget::{column, container, text};
use iced::{Alignment, Element, Length};
use scoutreporter_core::best_xi::formations::slot_label;
use scoutreporter_core::scouting::fee::fee_status;

use super::Message;
use super::bits::{chip, fee_text};
use super::compute::SquadComputed;
use crate::ctx::Ctx;
use crate::i18n::num;
use crate::screens::Route;
use crate::screens::best_xi::ui::{self, Ico, delta, fixed, ltr};
use crate::widgets::button::{Kind, Size};
use crate::widgets::grade::{StampSize, stamp};
use crate::widgets::{hr, panel, rich};
use crate::{fonts, theme};

pub fn view<'a>(ctx: &'a Ctx, comp: &'a SquadComputed, trial_id: Option<&'a str>) -> Element<'a, Message> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let scouting_count = comp.scouting.len();
    let intro = match (&comp.upgrades, scouting_count) {
        (Some(_), _) => tr.t("squad.upgrades.intro"),
        (None, n) if n > 0 => tr.t("squad.upgrades.allInSquad"),
        _ => tr.t("squad.upgrades.teaser"),
    };
    let head = ui::panel_head(tr.t("squad.upgrades.title"), vec![ui::muted_line(intro, theme::SM, dir)], None, dir);
    let Some(upgrades) = &comp.upgrades else {
        let mut col = column![head];
        if scouting_count == 0 {
            col = col.push(container(rich::muted(tr.parts("squad.upgrades.importHint", &[]), vec![("link", Message::Go(Route::Players))], ctx.colors(), theme::SM, dir)).padding([16, 16]));
        }
        return panel(col).into();
    };
    let name = |id: &str| comp.name(id).map_or_else(|| tr.t("squad.unknownPlayer"), str::to_string);
    let widths = [Length::Fixed(150.0), Length::FillPortion(2), Length::FillPortion(5)];
    let cell = |i: usize, e: Element<'a, Message>| -> Element<'a, Message> { container(e).width(widths[i]).padding([8, 12]).align_x(dir.start()).into() };
    let th = |i: usize, key: &str| cell(i, text(tr.t(key)).size(theme::SMALL).font(fonts::SEMIBOLD).style(theme::muted).into());
    let header = dir.row([th(0, "squad.upgrades.columns.pos"), th(1, "squad.upgrades.columns.starter"), th(2, "squad.upgrades.columns.best")]);
    let mut table = column![container(header).style(theme::table_header).width(Length::Fill), hr()].width(Length::Fill);
    for (k, u) in upgrades.iter().enumerate() {
        let setting = &comp.slots[u.indices[0]];
        let mut pos_line: Vec<Element<'a, Message>> = vec![text(ltr(slot_label(setting.slot), dir)).size(theme::SM).font(fonts::SEMIBOLD).into()];
        if u.indices.len() > 1 {
            pos_line.push(text(tr.f("squad.upgrades.times", &[("count", num(u.indices.len() as f64))])).size(theme::SM).style(theme::muted).into());
        }
        let find = ui::icon_button(Ico::Search, tr.t("scouting.squad.findTargets"), Kind::Link, Size::Sm, dir).height(22).padding(0).on_press(Message::FindTargets(k));
        let pos = column![dir.row(pos_line).spacing(4).align_y(Alignment::Center), find].spacing(4);
        let starter: Element<'a, Message> = match &u.starter {
            Some(st) => chip(ctx, &name(&st.id), Some(st.score), None, false, vec![]),
            None => text(tr.t("squad.nobody")).size(theme::SMALL).font(fonts::SEMIBOLD).style(theme::red_text).into(),
        };
        let best: Element<'a, Message> = if u.candidates.is_empty() {
            text(tr.t("scouting.squad.noneScouted")).size(theme::SMALL).style(theme::muted).into()
        } else {
            let mut list = column![].spacing(6).width(Length::Fill);
            for c in &u.candidates {
                let raw = comp.scout(&c.id).map(|p| &p.raw);
                let mut items: Vec<Element<'a, Message>> = vec![
                    stamp(c.score, StampSize::Sm),
                    ui::name_link(raw.map_or_else(String::new, |r| r.player.clone()), theme::SM, Message::OpenPlayer(c.id.clone())).into(),
                ];
                if let Some(r) = raw {
                    items.push(text(tr.f("squad.ageShort", &[("age", num(r.age as f64))])).size(theme::TINY).style(theme::muted).into());
                }
                items.push(text(fixed(tr, c.score, 1)).size(theme::SM).style(theme::muted).into());
                if let Some(st) = &u.starter {
                    items.push(delta(tr, c.score - st.score, 1.5, theme::SM));
                }
                if let Some(r) = raw {
                    items.push(fee_text(ctx, fee_status(r), r.transfer_value_range.as_deref()));
                }
                let left = dir.row(items).spacing(8).align_y(Alignment::Center).wrap();
                let mut actions: Vec<Element<'a, Message>> = Vec::new();
                if u.starter.is_some() {
                    actions.push(ui::icon_button(Ico::GitCompareArrows, tr.t("scouting.squad.compare"), Kind::Outline, Size::Sm, dir).height(28).on_press(Message::Compare(k, c.id.clone())).into());
                }
                let on = trial_id == Some(c.id.as_str());
                actions.push(ui::icon_button(Ico::FlaskConical, tr.t("scouting.squad.tryInSquad"), if on { Kind::SolidAlt } else { Kind::Outline }, Size::Sm, dir).height(28).on_press(Message::Try(c.id.clone())).into());
                list = list.push(dir.row([container(left).width(Length::Fill).into(), dir.row(actions).spacing(4).into()]).spacing(8).align_y(Alignment::Center));
            }
            list.into()
        };
        table = table.push(dir.row([cell(0, pos.into()), cell(1, starter), cell(2, best)]).align_y(Alignment::Start)).push(hr());
    }
    panel(column![head, table]).into()
}
