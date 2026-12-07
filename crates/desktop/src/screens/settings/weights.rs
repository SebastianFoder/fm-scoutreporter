//! Settings > Weights (WeightSettings in WeightConfig.tsx): weight profiles (the FM27 benchmarks
//! included) and every attribute's weight, the weighting (linear or squared), reset to the
//! benchmark, and a profile as JSON. Saved under "weightProfiles" through `Ctx::set_weight_config`.

use std::collections::HashMap;

use iced::widget::{button, column, container, pick_list, text, text_editor, text_input};
use iced::{Alignment, Element, Length, Theme};
use scoutreporter_core::attributes::{GOALKEEPING_KEYS, MENTAL_KEYS, PHYSICAL_KEYS, TECHNICAL_KEYS};
use scoutreporter_core::fm27::benchmarks::fm27_benchmark_profiles;
use scoutreporter_core::settings::{DEFAULT_PROFILE_ID, WEIGHT_MAX, clamp_weight, normalize_weight_profile};
use scoutreporter_core::weights::{BuiltIn, export_profile};
use scoutreporter_core::{AttributeKey, AttributeWeights, WeightEmphasis, WeightProfile};

use super::profiles::{self, Choice};
use crate::ctx::Ctx;
use crate::fonts;
use crate::i18n::{num, s};
use crate::screens::players::profile::sorted_by_label;
use crate::screens::{Action, Request};
use crate::theme::{self, alpha, colors};
use crate::widgets::button::{self as btn, Size};
use crate::widgets::{self, panel};

const STUDY_13B_URL: &str = "https://github.com/caiograco289/Fm-Match-Lab/blob/main/docs/studies/13b-value-by-position-random.md";

#[derive(Default)]
pub struct State {
    /// Weights being typed (the field keeps what is typed; the profile gets the clamped number).
    drafts: HashMap<AttributeKey, String>,
    json_open: bool,
    json: text_editor::Content,
    json_error: bool,
}

impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("weights::State").finish_non_exhaustive()
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Profile(Choice),
    Name(String),
    New,
    Duplicate,
    Delete,
    Emphasis(EmphasisChoice),
    Reset,
    Weight(AttributeKey, String),
    ToggleJson,
    Json(text_editor::Action),
    Export,
    Import,
    OpenUrl(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmphasisChoice {
    value: WeightEmphasis,
    label: String,
}

impl std::fmt::Display for EmphasisChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// `Number(v)` rounded and clamped, 0 for anything that is not a number (`safeNumber`).
fn safe_number(v: &str) -> f64 {
    clamp_weight(scoutreporter_core::util::js_number(v))
}

fn weight_of(p: &WeightProfile, k: AttributeKey) -> f64 {
    p.weights.get(k).unwrap_or(0.0)
}

/// The built-in default's name in the language; FM27 built-ins translated; any other as typed.
pub fn display_name(ctx: &Ctx, p: &WeightProfile) -> String {
    if p.id == DEFAULT_PROFILE_ID && p.name == "Default" { ctx.tr.t("settings.profiles.default") } else { ctx.profile_name(p) }
}

impl State {
    fn update_active(ctx: &mut Ctx, f: impl FnOnce(&mut WeightProfile)) {
        let mut config = ctx.prefs.weights.clone();
        let id = ctx.active_weights().profile.id.clone();
        if let Some(p) = config.profiles.iter_mut().find(|p| p.id == id) {
            f(p);
        }
        ctx.set_weight_config(config);
    }

    fn add(ctx: &mut Ctx, p: WeightProfile) {
        let mut config = ctx.prefs.weights.clone();
        config.active_id = p.id.clone();
        config.profiles.push(p);
        ctx.set_weight_config(config);
    }

    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        match msg {
            Message::Profile(c) => {
                let mut config = ctx.prefs.weights.clone();
                config.active_id = c.id;
                ctx.set_weight_config(config);
                self.drafts.clear();
            }
            Message::Name(name) => Self::update_active(ctx, |p| p.name = name),
            Message::New => {
                let mut weights = AttributeWeights::new();
                for &k in AttributeKey::ALL.iter() {
                    weights.set(k, 0.0);
                }
                let p = WeightProfile {
                    id: profiles::new_id(),
                    name: ctx.tr.t("settings.profiles.newName"),
                    weights,
                    emphasis: Some(WeightEmphasis::Linear),
                    ..Default::default()
                };
                Self::add(ctx, p);
                self.drafts.clear();
            }
            Message::Duplicate => {
                let a = ctx.active_weights().profile.clone();
                let name = ctx.tr.f("settings.profiles.copyName", &[("name", s(display_name(ctx, &a)))]);
                Self::add(ctx, WeightProfile { id: profiles::new_id(), name, built_in: None, ..a });
                self.drafts.clear();
            }
            Message::Delete => {
                let id = ctx.active_weights().profile.id.clone();
                let mut config = ctx.prefs.weights.clone();
                if config.profiles.len() > 1 {
                    config.profiles.retain(|p| p.id != id);
                    config.active_id = config.profiles[0].id.clone();
                    ctx.set_weight_config(config);
                }
                self.drafts.clear();
            }
            Message::Emphasis(e) => Self::update_active(ctx, |p| p.emphasis = Some(e.value)),
            Message::Reset => {
                let id = ctx.active_weights().profile.id.clone();
                if let Some(original) = fm27_benchmark_profiles().into_iter().find(|p| p.id == id) {
                    let original = normalize_weight_profile(original);
                    Self::update_active(ctx, |p| *p = original);
                }
                self.drafts.clear();
            }
            Message::Weight(k, v) => {
                let n = safe_number(&v);
                self.drafts.insert(k, v);
                Self::update_active(ctx, |p| p.weights.set(k, n));
            }
            Message::ToggleJson => {
                self.json_open = !self.json_open;
                self.json = text_editor::Content::new();
                self.json_error = false;
            }
            Message::Json(a) => {
                self.json.perform(a);
                self.json_error = false;
            }
            Message::Export => {
                self.json = text_editor::Content::with_text(&export_profile(&ctx.active_weights().profile));
                self.json_error = false;
            }
            Message::Import => {
                let parsed = serde_json::from_str::<serde_json::Value>(&self.json.text())
                    .ok()
                    .filter(|v| {
                        let nonempty = |k: &str| v.get(k).is_some_and(|x| !x.is_null() && x.as_str() != Some("") && x.as_bool() != Some(false));
                        nonempty("id") && nonempty("name") && v.get("weights").is_some_and(|w| !w.is_null())
                    })
                    .and_then(|v| serde_json::from_value::<WeightProfile>(v).ok());
                match parsed {
                    Some(p) => {
                        let p = normalize_weight_profile(p);
                        let mut config = ctx.prefs.weights.clone();
                        config.active_id = p.id.clone();
                        match config.profiles.iter_mut().find(|x| x.id == p.id) {
                            Some(existing) => *existing = p,
                            None => config.profiles.push(p),
                        }
                        ctx.set_weight_config(config);
                        self.drafts.clear();
                    }
                    None => self.json_error = true,
                }
            }
            Message::OpenUrl(u) => return Action::request(Request::OpenUrl(u)),
        }
        Action::none()
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let active = &ctx.active_weights().profile;
        let choices: Vec<Choice> = ctx.weight_profiles().iter().map(|p| Choice::new(&p.id, display_name(ctx, p))).collect();
        let head = profiles::header(ctx, choices, &active.id, &active.name, Message::Profile, Message::Name, Some(Message::New), Message::Duplicate, Message::Delete);

        let emphasis_choices = vec![
            EmphasisChoice { value: WeightEmphasis::Linear, label: tr.t("settings.weights.linear") },
            EmphasisChoice { value: WeightEmphasis::Squared, label: tr.t("settings.weights.emphasized") },
        ];
        let current = active.emphasis.unwrap_or(WeightEmphasis::Squared);
        let selected = emphasis_choices.iter().find(|c| c.value == current).cloned();
        let weighting = dir
            .row([
                widgets::small(tr.t("settings.weights.weighting")).width(Length::Fill).align_x(dir.text_start()).into(),
                pick_list(emphasis_choices, selected, Message::Emphasis).text_size(theme::SM).padding([5, 8]).style(theme::select).menu_style(theme::menu).into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center);
        let note: Element<'a, Message> = if active.built_in == Some(BuiltIn::Fm27) {
            let key = format!("settings.weights.profileDescriptions.{}", active.id);
            let key = if tr.has(&key) { key } else { "settings.weights.benchmark".to_string() };
            let text = widgets::rich::muted(tr.parts(&key, &[]), vec![("link", Message::OpenUrl(STUDY_13B_URL.into()))], ctx.colors(), theme::SMALL, dir);
            dir.row([container(text).width(Length::Fill).into(), btn::outline(tr.t("settings.weights.resetToBenchmark"), Size::Sm).on_press(Message::Reset).into()])
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
        } else {
            widgets::para_muted(tr.t("settings.weights.linearNote"), dir).into()
        };
        let basis = container(column![weighting, note].spacing(8)).padding([10, 12]).width(Length::Fill).style(|t: &Theme| container::Style {
            background: Some(colors(t).paper.into()),
            border: iced::border::rounded(theme::RADIUS),
            ..Default::default()
        });

        let groups = column![
            self.group(ctx, "technical", TECHNICAL_KEYS, active),
            self.group(ctx, "mental", MENTAL_KEYS, active),
            self.group(ctx, "physical", PHYSICAL_KEYS, active),
            self.group(ctx, "goalkeeping", GOALKEEPING_KEYS, active),
        ];

        let summary = button(text(tr.t("settings.weights.json.title")).size(theme::SM).font(fonts::SEMIBOLD)).padding([8, 12]).width(Length::Fill).style(theme::button_ghost).on_press(Message::ToggleJson);
        let mut json: Vec<Element<'a, Message>> = vec![summary.into()];
        if self.json_open {
            let editor = text_editor(&self.json)
                .placeholder(tr.t("settings.weights.json.placeholder"))
                .on_action(Message::Json)
                .height(128)
                .size(12)
                .font(iced::Font::MONOSPACE)
                .padding(10)
                .style(|t: &Theme, st| {
                    let c = colors(t);
                    let mut s = text_editor::default(t, st);
                    s.background = c.surface.into();
                    s.border = iced::Border { color: if matches!(st, text_editor::Status::Focused { .. }) { c.series1 } else { c.line }, width: 1.0, radius: theme::RADIUS.into() };
                    s.value = c.ink;
                    s.placeholder = alpha(c.muted, 0.8);
                    s
                });
            let mut inner: Vec<Element<'a, Message>> = vec![
                btn::group(vec![btn::outline(tr.t("common.export"), Size::Sm).on_press(Message::Export).into(), btn::outline(tr.t("common.import"), Size::Sm).on_press(Message::Import).into()], dir),
                editor.into(),
            ];
            if self.json_error {
                inner.push(widgets::para(tr.t("settings.weights.json.invalid"), dir).style(theme::red_text).into());
            }
            json.push(widgets::hr().into());
            json.push(container(column(inner).spacing(8)).padding([12, 12]).into());
        }
        let json = container(column(json)).style(|t: &Theme| container::Style {
            border: iced::Border { color: colors(t).line, width: 1.0, radius: theme::RADIUS.into() },
            ..Default::default()
        });

        panel(column![widgets::para_muted(tr.t("settings.weights.intro"), dir), head, basis, groups, json].spacing(16)).padding([16, 20]).into()
    }

    fn group<'a>(&'a self, ctx: &'a Ctx, key: &str, keys: &'static [AttributeKey], active: &WeightProfile) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let used = keys.iter().filter(|&&k| weight_of(active, k) > 0.0).count();
        let title = profiles::group_title(ctx, tr.t(&format!("fm.attributeGroups.{key}")), tr.f("settings.weights.weighted", &[("count", num(used as f64))]));
        let rows = sorted_by_label(ctx, keys).into_iter().map(|(k, label)| {
            let w = weight_of(active, k);
            let on = w > 0.0;
            let share = (w / WEIGHT_MAX).clamp(0.0, 1.0);
            let bar = container(
                dir.row([
                    container(iced::widget::space()).width(Length::FillPortion(((share * 1000.0).round() as u16).max(1))).height(6).style(|t: &Theme| container::Style {
                        background: Some(colors(t).series1.into()),
                        border: iced::border::rounded(999),
                        ..Default::default()
                    }).into(),
                    iced::widget::space().width(Length::FillPortion((((1.0 - share) * 1000.0).round() as u16).max(1))).into(),
                ]),
            )
            .width(64)
            .height(6)
            .clip(true)
            .style(|t: &Theme| container::Style { background: Some(alpha(colors(t).line, 0.7).into()), border: iced::border::rounded(999), ..Default::default() });
            let bar: Element<'a, Message> = if on { bar.into() } else { container(iced::widget::space()).width(64).height(6).style(|t: &Theme| container::Style { background: Some(alpha(colors(t).line, 0.7).into()), border: iced::border::rounded(999), ..Default::default() }).into() };
            let value = self.drafts.get(&k).cloned().unwrap_or_else(|| scoutreporter_core::util::js_number_string(w));
            let input = text_input("", &value)
                .on_input(move |v| Message::Weight(k, v))
                .size(theme::SM)
                .padding([5, 8])
                .width(56)
                .align_x(iced::alignment::Horizontal::Right)
                .font(if on { fonts::SEMIBOLD } else { fonts::REGULAR })
                .style(theme::field);
            let label = text(label).size(theme::SM).font(if on { fonts::SEMIBOLD } else { fonts::REGULAR }).style(if on { theme::ink } else { theme::muted }).width(Length::Fill).align_x(dir.text_start());
            dir.row([label.into(), dir.row([bar, input.into()]).spacing(8).align_y(Alignment::Center).into()]).spacing(12).align_y(Alignment::Center).into()
        });
        column![title, column(rows).spacing(3).padding([4, 0])].into()
    }
}
