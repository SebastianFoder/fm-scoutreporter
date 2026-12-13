//! A player's profile (PlayerProfile.tsx, PlayerAttributesClient.tsx, players/[id]/page.tsx):
//! grades, facts, the attributes now or at full potential, the FM27 roles and the development plan.
//! The side panel shows the same profile in one column ([`Layout::Panel`]).

use iced::widget::{column, container, text};
use iced::{Alignment, Element, Length};
use scoutreporter_core::attributes::{AttrMap, AttributeGroup, AttributeKey};
use scoutreporter_core::fm27::benchmarks::is_goalkeeper_position;
use scoutreporter_core::fm27::player_scores::fm27_player_scores;
use scoutreporter_core::scoring::scale_score;
use scoutreporter_core::text::compare_names;
use scoutreporter_core::{Player, settings::Thresholds};

use super::model::estimated_counts;
use super::{estimated_title, fm27, grade_title};
use crate::ctx::Ctx;
use crate::fonts;
use crate::i18n::{num, s};
use crate::icons::{self, Icon};
use crate::rtl::Dir;
use crate::screens::Action;
use crate::theme;
use crate::widgets::button::{self, Kind, Size};
use crate::widgets::grade::{self, StampSize};
use crate::widgets::{self, attribute, panel, position_map, segmented, selectable as sel};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    #[default]
    Page,
    Panel,
}

/// How the grades at the top score (PlayerProfile's `scoring`): with the active weight profile
/// (where the screen scores with it: the list, compare, the full page), or the best FM27 role.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scoring {
    #[default]
    Fm27,
    Profile,
}

#[derive(Debug, Default)]
pub struct State {
    /// The attributes at full potential instead of now.
    pub potential: bool,
}

#[derive(Clone, Debug)]
pub enum Message {
    /// Back to the list (handled by the Players screen).
    Back,
    Potential(bool),
    OpenUrl(String),
}

impl State {
    pub fn update(&mut self, msg: Message, _ctx: &mut Ctx) -> Action<Message> {
        match msg {
            Message::Back => Action::none(),
            Message::Potential(on) => {
                self.potential = on;
                Action::none()
            }
            Message::OpenUrl(u) => Action::request(crate::screens::Request::OpenUrl(u)),
        }
    }

    /// The full page for a player (from the player list, or the squad when only it has them).
    pub fn view<'a>(&'a self, ctx: &'a Ctx, player: Option<&'a Player>) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let back_label = tr.t("fm.terms.players");
        let back = iced::widget::button(
            dir.row([icons::directed(Icon::ArrowLeft, 16.0, dir).style(icons::muted).into(), widgets::small(back_label).size(theme::SM).into()])
                .spacing(4)
                .align_y(Alignment::Center),
        )
        .padding(0)
        .style(theme::button_link)
        .on_press(Message::Back);
        let back = container(back).width(Length::Fill).align_x(dir.start());
        let Some(p) = player else {
            let title = widgets::title(tr.t("players.notFound.title")).width(Length::Fill).align_x(dir.text_start());
            let body = widgets::rich::muted(tr.parts("players.notFound.body", &[]), vec![("link", Message::Back)], ctx.colors(), theme::SM, dir);
            return widgets::page(column![back, title, body].spacing(8), 768.0);
        };
        let content = view_player(ctx, p, Layout::Page, Scoring::Profile, self.potential, Message::Potential, Message::OpenUrl);
        widgets::page(column![back, content].spacing(16), 1280.0)
    }
}

/// One grade at the top: the stamp, its label, the profile or role and the value.
fn grade_line<'a, M: 'a>(ctx: &'a Ctx, label: String, name: String, value: String, score: f64, mark: Option<String>, dir: Dir) -> Element<'a, M> {
    let mut v = String::new();
    if let Some(m) = mark {
        v.push_str(&m);
    }
    v.push_str(&value);
    let line = dir.row([sel(text(name).size(theme::SM).font(fonts::SEMIBOLD)), sel(text(v).size(theme::SM).style(theme::muted))]).spacing(4);
    let stamp = widgets::tip(grade::stamp(score, StampSize::Lg), grade_title(ctx, &label, score), iced::widget::tooltip::Position::Bottom);
    dir.row([stamp, column![sel(text(label).size(theme::TINY).style(theme::muted)), line].spacing(1).align_x(dir.start()).into()])
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
}

fn fact<'a, M: 'a>(label: String, value: String, strong: bool, muted: bool, dir: Dir) -> Element<'a, M> {
    let v = text(value).wrapping(text::Wrapping::None);
    let v = if strong { v.size(18).font(fonts::BOLD) } else { v.size(theme::SM).font(fonts::SEMIBOLD) };
    let v = if muted { v.style(theme::muted) } else { v };
    column![sel(text(label).size(theme::TINY).style(theme::muted)), sel(v)].spacing(1).width(Length::Fill).align_x(dir.start()).clip(true).into()
}

/// Lay out cells in rows of `per_row`.
fn grid<'a, M: 'a>(cells: Vec<Element<'a, M>>, per_row: usize, spacing_x: f32, spacing_y: f32, dir: Dir) -> Element<'a, M> {
    let mut rows = Vec::new();
    let mut it = cells.into_iter().peekable();
    while it.peek().is_some() {
        let mut r: Vec<Element<'a, M>> = it.by_ref().take(per_row).collect();
        while r.len() < per_row {
            r.push(iced::widget::space().width(Length::Fill).into());
        }
        rows.push(dir.row(r).spacing(spacing_x).into());
    }
    column(rows).spacing(spacing_y).into()
}

/// Everything about one player, as the page or the side panel shows it.
pub fn view_player<'a, M: Clone + 'static>(
    ctx: &'a Ctx,
    p: &'a Player,
    layout: Layout,
    scoring: Scoring,
    show_potential: bool,
    on_potential: impl Fn(bool) -> M + 'a,
    on_link: impl Fn(String) -> M + Clone + 'a,
) -> Element<'a, M> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let is_panel = layout == Layout::Panel;
    let raw = &p.raw;
    let scores = fm27_player_scores(p);
    let active = ctx.active_weights();

    // Grades: the active weight profile (as the table scores), or the best FM27 role (also when the
    // profile has no weights).
    let (now, potential) = if scoring == Scoring::Profile && active.has_weights() {
        let name = ctx.profile_name(&active.profile);
        let compiled = active.compiled();
        let now = compiled.average(&raw.attrs);
        let pot = p.potential.as_ref().map(|pr| compiled.average(&pr.attributes));
        ((name.clone(), tr.fixed(scale_score(now), 2), now), pot.map(|a| (name, tr.fixed(scale_score(a), 2), a)))
    } else {
        let g = |r: scoutreporter_core::fm27::benchmarks::RoleScore| (r.role.as_str().to_string(), tr.fixed(r.score, 1), r.score);
        (g(scores.best), scores.best_potential.map(g))
    };
    let (ranged, unknown) = estimated_counts(p);
    let mark = (ranged + unknown > 0).then(|| "~".to_string());
    let _ = estimated_title(ctx, ranged, unknown);
    let mut grades = vec![grade_line(ctx, tr.t("players.profile.now"), now.0, now.1, now.2, mark, dir)];
    if let Some(g) = potential {
        grades.push(grade_line(ctx, tr.t("fm.terms.potential"), g.0, g.1, g.2, None, dir));
    }
    let grades = fm27::wrap_row(grades, dir);

    let mut facts: Vec<Element<'a, M>> = Vec::new();
    if let Some(v) = raw.current_ability {
        facts.push(fact(tr.t("fm.attributes.currentAbility"), v.to_string(), true, false, dir));
    }
    if let Some(v) = raw.potential_ability {
        facts.push(fact(tr.t("fm.attributes.potentialAbility"), v.to_string(), true, false, dir));
    }
    if let Some(v) = raw.professionalism {
        facts.push(fact(tr.t("fm.attributes.professionalism"), v.to_string(), false, false, dir));
    }
    facts.push(fact(tr.t("fm.terms.value"), raw.transfer_value_range.clone().unwrap_or_else(|| tr.t("players.profile.noValuation")), false, false, dir));
    facts.push(fact(tr.t("fm.terms.wage"), raw.wage.clone().filter(|w| !w.is_empty()).unwrap_or_else(|| tr.t("players.profile.noWage")), false, false, dir));
    facts.push(fact(tr.t("players.profile.contractExpires"), raw.expires.clone(), false, false, dir));
    facts.push(fact(tr.t("fm.terms.rightFoot"), raw.right_foot.clone(), false, false, dir));
    facts.push(fact(tr.t("fm.terms.leftFoot"), raw.left_foot.clone(), false, false, dir));
    facts.push(fact(tr.t("players.profile.id"), raw.unique_id.clone(), false, true, dir));
    let facts = grid(facts, if is_panel { 2 } else { 3 }, 24.0, 12.0, dir);

    let name = sel(text(raw.player.clone()).size(if is_panel { 22.4 } else { 28.0 }).font(fonts::BOLD).width(Length::Fill).align_x(dir.text_start()));
    let subtitle = sel(widgets::para_muted(
        tr.f(
            "players.profile.subtitle",
            &[("position", s(raw.position.clone())), ("age", num(raw.age)), ("eu", s(if raw.eu_national { "yes" } else { "no" }))],
        ),
        dir,
    )
    .size(theme::TEXT));
    let map = position_map::view(&raw.position, 102.0);
    let header: Element<'a, M> = if is_panel {
        let facts_row = dir.row([container(facts).width(Length::Fill).into(), map]).spacing(20).align_y(Alignment::Start);
        column![name, subtitle, grades, facts_row].spacing(12).into()
    } else {
        let left = column![name, subtitle, grades, container(facts).max_width(672)].spacing(12).width(Length::Fill);
        dir.row([left.into(), map]).spacing(20).align_y(Alignment::Start).into()
    };
    let header = panel(header).padding([16, 20]);

    let mut parts: Vec<Element<'a, M>> = vec![header.into()];
    if let Some(proj) = &p.potential {
        let toggle = segmented::view(
            &[(false, tr.t("players.profile.current")), (true, tr.t("players.profile.fullPotential"))],
            show_potential,
            on_potential,
            Size::Sm,
            dir,
        );
        let mut items = vec![toggle];
        if show_potential {
            let mut note = tr.f("players.profile.estimated", &[("pa", num(proj.pa)), ("ca", num(proj.ca))]);
            if proj.capped {
                note.push(' ');
                note.push_str(&tr.t("players.profile.capped"));
            }
            items.push(sel(widgets::para_muted(note, dir)));
        }
        parts.push(dir.row(items).spacing(12).align_y(Alignment::Center).into());
    }

    let goalkeeper = is_goalkeeper_position(&raw.position);
    let attrs = match (&p.potential, show_potential) {
        (Some(pr), true) => attributes_panel(ctx, &pr.attributes, Some(&raw.attrs), goalkeeper),
        _ => attributes_panel(ctx, &raw.attrs, None, goalkeeper),
    };
    let roles = fm27::role_panel(ctx, &scores, raw.age);
    if is_panel {
        parts.push(attrs);
        parts.push(roles);
    } else {
        parts.push(dir.row([container(attrs).width(Length::Fill).into(), container(roles).width(352).into()]).spacing(16).align_y(Alignment::Start).into());
    }
    parts.push(fm27::development_panel(ctx, p, &scores, true, on_link));
    column(parts).spacing(16).into()
}

const GK_PANEL_KEYS: [AttributeKey; 13] = {
    use AttributeKey::*;
    [AerialReach, CommandOfArea, Communication, Eccentricity, FirstTouch, Handling, Kicking, OneOnOnes, Passing, Punching, Reflexes, RushingOutTendency, Throwing]
};
const GK_TECHNICAL_KEYS: [AttributeKey; 3] = [AttributeKey::FreeKickTaking, AttributeKey::PenaltyTaking, AttributeKey::Technique];

/// Keys sorted by their name in the language (FM lists attributes alphabetically).
pub fn sorted_by_label(ctx: &Ctx, keys: &[AttributeKey]) -> Vec<(AttributeKey, String)> {
    let mut labelled: Vec<(AttributeKey, String)> = keys.iter().map(|&k| (k, ctx.tr.attribute(k))).collect();
    labelled.sort_by(|a, b| compare_names(&a.1, &b.1).then_with(|| a.1.cmp(&b.1)));
    labelled
}

fn attr_row<'a, M: 'a>(ctx: &'a Ctx, label: String, value: u8, base: Option<u8>, t: &Thresholds, small: bool) -> Element<'a, M> {
    let dir = ctx.dir;
    let mut end: Vec<Element<'a, M>> = Vec::new();
    if let Some(b) = base.filter(|&b| value > b) {
        let d = value - b;
        let delta = text(format!("+{d}")).size(theme::TINY).font(fonts::SEMIBOLD).style(theme::positive_text);
        end.push(widgets::tip(delta, ctx.tr.f("players.attributes.deltaTitle", &[("delta", num(d))]), iced::widget::tooltip::Position::Top));
    }
    end.push(attribute::cell(value, t, false, 28.0, 22.0));
    let label = text(label).size(if small { theme::SMALL } else { theme::SM }).wrapping(text::Wrapping::None).width(Length::Fill).align_x(dir.text_start());
    let r = dir.row([sel(label), dir.row(end).spacing(6).align_y(Alignment::Center).into()]).spacing(12).align_y(Alignment::Center);
    column![container(r).padding([3, 0]), widgets::hr()].into()
}

fn attr_column<'a, M: 'a>(ctx: &'a Ctx, title: String, keys: &[AttributeKey], attrs: &AttrMap<u8>, base: Option<&AttrMap<u8>>, small: bool) -> Element<'a, M> {
    let t = ctx.thresholds();
    let rows = sorted_by_label(ctx, keys).into_iter().map(|(k, label)| attr_row(ctx, label, attrs[k], base.map(|b| b[k]), &t, small));
    column![sel(widgets::section_title(title).width(Length::Fill).align_x(ctx.dir.text_start())), column(rows)].spacing(6).width(Length::Fill).into()
}

/// FM-style attribute columns: label at the start, banded value at the end. `base`: show gains over it.
pub fn attributes_panel<'a, M: 'a>(ctx: &'a Ctx, attrs: &AttrMap<u8>, base: Option<&AttrMap<u8>>, goalkeeper: bool) -> Element<'a, M> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let g = |k: &str| tr.t(&format!("fm.attributeGroups.{k}"));
    let body: Element<'a, M> = if goalkeeper {
        dir.row([
            attr_column(ctx, g("goalkeeping"), &GK_PANEL_KEYS, attrs, base, false),
            attr_column(ctx, g("mental"), AttributeGroup::Mental.keys(), attrs, base, false),
            column![
                attr_column(ctx, g("physical"), AttributeGroup::Physical.keys(), attrs, base, false),
                attr_column(ctx, g("technical"), &GK_TECHNICAL_KEYS, attrs, base, true),
            ]
            .spacing(20)
            .width(Length::Fill)
            .into(),
        ])
        .spacing(24)
        .into()
    } else {
        // Goalkeeping in three columns under the outfield groups.
        let gk = sorted_by_label(ctx, AttributeGroup::Goalkeeping.keys());
        let t = ctx.thresholds();
        let per = gk.len().div_ceil(3);
        let cols: Vec<Element<'a, M>> = gk
            .chunks(per.max(1))
            .map(|chunk| column(chunk.iter().map(|(k, label)| attr_row(ctx, label.clone(), attrs[*k], base.map(|b| b[*k]), &t, true))).width(Length::Fill).into())
            .collect();
        column![
            dir.row([
                attr_column(ctx, g("technical"), AttributeGroup::Technical.keys(), attrs, base, false),
                attr_column(ctx, g("mental"), AttributeGroup::Mental.keys(), attrs, base, false),
                attr_column(ctx, g("physical"), AttributeGroup::Physical.keys(), attrs, base, false),
            ])
            .spacing(24),
            widgets::hr(),
            sel(widgets::section_title(g("goalkeeping")).width(Length::Fill).align_x(dir.text_start())),
            dir.row(cols).spacing(24),
        ]
        .spacing(12)
        .into()
    };
    panel(body).padding([16, 16]).into()
}

/// The "Full page" and close buttons over the side panel.
pub fn panel_bar<'a, M: Clone + 'a>(ctx: &'a Ctx, full_page: M, close: M) -> Element<'a, M> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let full = iced::widget::button(
        dir.row([icons::icon(Icon::Maximize, 14.0).style(icons::muted).into(), widgets::small(tr.t("players.panel.fullPage")).into()]).spacing(6).align_y(Alignment::Center),
    )
    .padding([6, 10])
    .style(theme::button_ghost)
    .on_press(full_page);
    let x = widgets::tip(button::icon(crate::icons::Icon::X, Kind::Icon, Size::Sm).on_press(close), tr.t("players.panel.closeTitle"), iced::widget::tooltip::Position::Bottom);
    let r = dir.row([
        text(tr.t("fm.terms.player")).size(theme::SMALL).font(fonts::SEMIBOLD).style(theme::muted).width(Length::Fill).align_x(dir.text_start()).into(),
        full.into(),
        x,
    ])
    .spacing(4)
    .align_y(Alignment::Center);
    column![container(r).padding([6, 16]).style(|t: &iced::Theme| container::Style { background: Some(theme::colors(t).surface.into()), ..Default::default() }), widgets::hr()].into()
}
