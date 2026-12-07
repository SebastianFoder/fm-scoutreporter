//! Settings > Columns (HighlightSettings in HighlightedAttributesConfig.tsx): which attributes the
//! player list and Compare show as columns, saved as profiles under "highlightProfiles"
//! (`Ctx::set_highlights`).

use iced::widget::{button, checkbox, column, text};
use iced::{Alignment, Element, Length, Theme};
use scoutreporter_core::AttributeKey;
use scoutreporter_core::settings::{DEFAULT_PROFILE_ID, HighlightProfile};

use super::profiles::{self, Choice};
use crate::ctx::Ctx;
use crate::fonts;
use crate::i18n::{num, s};
use crate::screens::Action;
use crate::screens::players::profile::sorted_by_label;
use crate::theme::{self, alpha, colors};
use crate::widgets::{self, panel};

/// The Columns tab's groups (the React component's own lists: First Touch and Passing are
/// technical here, unlike the goalkeeper attribute panel).
const GOALKEEPING: &[AttributeKey] = {
    use AttributeKey::*;
    &[AerialReach, CommandOfArea, Communication, Eccentricity, Handling, Kicking, OneOnOnes, Punching, Reflexes, RushingOutTendency, Throwing]
};
const TECHNICAL: &[AttributeKey] = {
    use AttributeKey::*;
    &[Corners, Crossing, Dribbling, Finishing, FirstTouch, FreeKickTaking, PenaltyTaking, Heading, LongShots, LongThrows, Marking, Passing, Tackling, Technique]
};
const MENTAL: &[AttributeKey] = {
    use AttributeKey::*;
    &[Aggression, Anticipation, Bravery, Composure, Concentration, Decisions, Determination, Flair, Leadership, OffTheBall, Positioning, TeamWork, Vision, WorkRate]
};
const PHYSICAL: &[AttributeKey] = {
    use AttributeKey::*;
    &[Acceleration, Agility, Balance, JumpingReach, NaturalFitness, Pace, Stamina, Strength]
};

#[derive(Debug, Default)]
pub struct State {}

#[derive(Clone, Debug)]
pub enum Message {
    Profile(Choice),
    Name(String),
    New,
    Duplicate,
    Delete,
    Toggle(AttributeKey),
}

fn display_name(ctx: &Ctx, p: &HighlightProfile) -> String {
    if p.id == DEFAULT_PROFILE_ID && p.name == "Default" { ctx.tr.t("settings.profiles.default") } else { p.name.clone() }
}

fn active(ctx: &Ctx) -> HighlightProfile {
    let c = &ctx.prefs.highlights;
    c.profiles.get(c.active_index()).cloned().unwrap_or_default()
}

impl State {
    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        let mut config = ctx.prefs.highlights.clone();
        let id = active(ctx).id;
        let edit = |config: &mut scoutreporter_core::settings::HighlightConfig, f: &dyn Fn(&mut HighlightProfile)| {
            if let Some(p) = config.profiles.iter_mut().find(|p| p.id == id) {
                f(p);
            }
        };
        match msg {
            Message::Profile(c) => config.active_id = c.id,
            Message::Name(name) => edit(&mut config, &|p| p.name = name.clone()),
            Message::New => {
                let p = HighlightProfile { id: profiles::new_id(), name: ctx.tr.t("settings.profiles.newName"), ..Default::default() };
                config.active_id = p.id.clone();
                config.profiles.push(p);
            }
            Message::Duplicate => {
                let a = active(ctx);
                let name = ctx.tr.f("settings.profiles.copyName", &[("name", s(display_name(ctx, &a)))]);
                let p = HighlightProfile { id: profiles::new_id(), name, ..a };
                config.active_id = p.id.clone();
                config.profiles.push(p);
            }
            Message::Delete => {
                if config.profiles.len() <= 1 {
                    return Action::none();
                }
                config.profiles.retain(|p| p.id != id);
                config.active_id = config.profiles[0].id.clone();
            }
            Message::Toggle(k) => edit(&mut config, &|p| match p.highlighted.iter().position(|h| h == k.as_str()) {
                Some(i) => {
                    p.highlighted.remove(i);
                }
                None => p.highlighted.push(k.as_str().to_string()),
            }),
        }
        ctx.set_highlights(config);
        Action::none()
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let a = active(ctx);
        let choices: Vec<Choice> = ctx.prefs.highlights.profiles.iter().map(|p| Choice::new(&p.id, display_name(ctx, p))).collect();
        let head = profiles::header(ctx, choices, &a.id, &a.name, Message::Profile, Message::Name, Some(Message::New), Message::Duplicate, Message::Delete);
        let group = |key: &str, keys: &'static [AttributeKey]| -> Element<'a, Message> {
            let on = |k: AttributeKey| a.highlighted.iter().any(|h| h == k.as_str());
            let shown = keys.iter().filter(|&&k| on(k)).count();
            let title = profiles::group_title(ctx, tr.t(&format!("fm.attributeGroups.{key}")), tr.f("settings.columns.shown", &[("count", num(shown as f64))]));
            let items: Vec<Element<'a, Message>> = sorted_by_label(ctx, keys)
                .into_iter()
                .map(|(k, label)| {
                    let checked = on(k);
                    let cb = checkbox(checked).size(16).style(theme::check).on_toggle(move |_| Message::Toggle(k));
                    let l = text(label).size(theme::SM).font(if checked { fonts::SEMIBOLD } else { fonts::REGULAR }).style(if checked { theme::ink } else { theme::muted });
                    button(dir.row([cb.into(), l.into()]).spacing(8).align_y(Alignment::Center))
                        .width(Length::Fill)
                        .padding([4, 6])
                        .style(|t: &Theme, st| {
                            let c = colors(t);
                            let hovered = matches!(st, button::Status::Hovered | button::Status::Pressed);
                            button::Style { background: hovered.then(|| alpha(c.ink, 0.05).into()), text_color: c.ink, border: iced::border::rounded(4), ..Default::default() }
                        })
                        .on_press(Message::Toggle(k))
                        .into()
                })
                .collect();
            let mut rows: Vec<Element<'a, Message>> = Vec::new();
            let mut it = items.into_iter();
            loop {
                let Some(first) = it.next() else { break };
                let second: Element<'a, Message> = it.next().unwrap_or_else(|| iced::widget::space().width(Length::Fill).into());
                rows.push(dir.row([first, second]).spacing(12).into());
            }
            column![title, column(rows).padding([6, 0])].into()
        };
        let groups = column![group("technical", TECHNICAL), group("mental", MENTAL), group("physical", PHYSICAL), group("goalkeeping", GOALKEEPING)];
        panel(column![widgets::para_muted(tr.t("settings.columns.intro"), dir), head, groups].spacing(16)).padding([16, 20]).into()
    }
}
