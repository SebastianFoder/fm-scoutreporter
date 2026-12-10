//! Settings > Look > Attribute colours (AttributeColourSettings in AttributeColorConfig.tsx): the
//! value an attribute needs for each colour band, saved as profiles under
//! "attributeColorProfiles" (`Ctx::set_colours`). The preview stays left to right.

use std::collections::HashMap;

use iced::widget::{column, container, row, text, text_input};
use iced::{Alignment, Element, Length};
use scoutreporter_core::settings::{AttributeBand, ColourProfile, DEFAULT_PROFILE_ID, Thresholds};

use super::profiles::{self, Choice};
use crate::ctx::Ctx;
use crate::fonts;
use crate::i18n::{num, s};
use crate::screens::Action;
use crate::theme;
use crate::widgets::{self, attribute};

#[derive(Debug, Default)]
pub struct State {
    /// Values being typed, by band.
    drafts: HashMap<&'static str, String>,
}

#[derive(Clone, Debug)]
pub enum Message {
    Profile(Choice),
    Name(String),
    Duplicate,
    Delete,
    Value(BandKey, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandKey {
    Excellent,
    Good,
    Average,
}

impl BandKey {
    fn key(self) -> &'static str {
        match self {
            BandKey::Excellent => "excellent",
            BandKey::Good => "good",
            BandKey::Average => "average",
        }
    }
}

fn display_name(ctx: &Ctx, p: &ColourProfile) -> String {
    if p.id == DEFAULT_PROFILE_ID && p.name == "Default" { ctx.tr.t("settings.profiles.default") } else { p.name.clone() }
}

impl State {
    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        let mut config = ctx.prefs.colours.clone();
        let i = config.active_index();
        match msg {
            Message::Profile(c) => {
                config.active_id = c.id;
                self.drafts.clear();
            }
            Message::Name(name) => {
                if let Some(p) = config.profiles.get_mut(i) {
                    p.name = name;
                }
            }
            Message::Duplicate => {
                let Some(a) = config.profiles.get(i).cloned() else { return Action::none() };
                let p = ColourProfile { id: profiles::new_id(), name: ctx.tr.f("settings.profiles.copyName", &[("name", s(display_name(ctx, &a)))]), thresholds: a.thresholds };
                config.active_id = p.id.clone();
                config.profiles.push(p);
                self.drafts.clear();
            }
            Message::Delete => {
                if config.profiles.len() <= 1 {
                    return Action::none();
                }
                let id = config.active_id.clone();
                config.profiles.retain(|p| p.id != id);
                config.active_id = config.profiles[0].id.clone();
                self.drafts.clear();
            }
            Message::Value(band, v) => {
                // `Number(v) || 0`, unclamped until the next load, as the web app.
                let n = scoutreporter_core::util::js_number(&v);
                let n = if n.is_nan() { 0.0 } else { n };
                self.drafts.insert(band.key(), v);
                if let Some(p) = config.profiles.get_mut(i) {
                    let t: &mut Thresholds = &mut p.thresholds;
                    match band {
                        BandKey::Excellent => t.excellent = n,
                        BandKey::Good => t.good = n,
                        BandKey::Average => t.average = n,
                    }
                }
            }
        }
        ctx.set_colours(config);
        Action::none()
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let config = &ctx.prefs.colours;
        let a = config.profiles.get(config.active_index());
        let t = ctx.thresholds();
        let choices: Vec<Choice> = config.profiles.iter().map(|p| Choice::new(&p.id, display_name(ctx, p))).collect();
        let head = profiles::header(
            ctx,
            choices,
            a.map(|a| a.id.as_str()).unwrap_or_default(),
            a.map(|a| a.name.as_str()).unwrap_or_default(),
            Message::Profile,
            Message::Name,
            None,
            Message::Duplicate,
            Message::Delete,
        );
        let fmt = |v: f64| tr.int(v);
        let band_row = |band: AttributeBand, key: Option<BandKey>| -> Element<'a, Message> {
            let value = match band {
                AttributeBand::Excellent => t.excellent,
                AttributeBand::Good => t.good,
                AttributeBand::Average => t.average,
                AttributeBand::Low => (t.average - 1.0).max(1.0),
            };
            let pretty = tr.t(&format!("settings.colours.bands.{}", band.as_str()));
            let sample = attribute::cell_text(fmt(value), band, 28.0, 22.0);
            let name: Element<'a, Message> = dir.row([sample, text(pretty).size(theme::SM).into()]).spacing(10).align_y(Alignment::Center).into();
            let input: Element<'a, Message> = match key {
                Some(k) => {
                    let v = self.drafts.get(k.key()).cloned().unwrap_or_else(|| scoutreporter_core::util::js_number_string(value));
                    text_input("", &v).on_input(move |v| Message::Value(k, v)).size(theme::SM).padding([5, 8]).width(64).align_x(iced::alignment::Horizontal::Right).style(theme::field).into()
                }
                None => widgets::rich::muted(tr.parts("settings.colours.below", &[("value", num(t.average))]), vec![], ctx.colors(), theme::SM, dir),
            };
            column![
                dir.row([container(name).width(Length::FillPortion(1)).into(), container(input).width(Length::FillPortion(1)).align_x(dir.start()).into()]).padding([6, 8]).align_y(Alignment::Center),
                widgets::hr()
            ]
            .into()
        };
        let head_row = dir
            .row([
                text(tr.t("settings.colours.band")).size(theme::TINY).font(fonts::SEMIBOLD).style(theme::muted).width(Length::FillPortion(1)).into(),
                text(tr.t("settings.colours.minValue")).size(theme::TINY).font(fonts::SEMIBOLD).style(theme::muted).width(Length::FillPortion(1)).into(),
            ])
            .padding([6, 8]);
        let table = column![
            container(head_row).style(theme::table_header),
            widgets::hr(),
            band_row(AttributeBand::Excellent, Some(BandKey::Excellent)),
            band_row(AttributeBand::Good, Some(BandKey::Good)),
            band_row(AttributeBand::Average, Some(BandKey::Average)),
            band_row(AttributeBand::Low, None),
        ];
        // The preview is a picture of the scale: left to right in every language.
        let cells = row((1..=20u8).map(|v| attribute::cell(v, &t, false, 28.0, 22.0))).spacing(4).wrap();
        let preview = column![widgets::para_muted(tr.t("settings.colours.preview"), dir), cells].spacing(6);
        column![widgets::para_muted(tr.t("settings.colours.intro"), dir), head, table, preview].spacing(16).width(Length::Fill).into()
    }
}
