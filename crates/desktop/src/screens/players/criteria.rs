//! The search criteria bar (CriteriaBar.tsx): natural positions, age, fee and wage ceilings as
//! dropdowns, saved filters, the result count and a removable chip per criterion.

use iced::widget::{Space, button, checkbox, column, container, pin, text, text_input};
use iced::{Alignment, Background, Border, Element, Length, Theme};
use scoutreporter_core::best_xi::formations::slot_label;
use scoutreporter_core::best_xi::money::parse_budget_input;
use scoutreporter_core::position_slots::PositionSlot;
use scoutreporter_core::scouting::criteria::{ALL_SLOTS, CriterionKey, PlayerCriteria, active_criteria, without_criterion};
use scoutreporter_core::scouting::shortlists::SavedView;

use super::dropdown::drop_down;
use super::fm27::wrap_row;
use super::glyphs::{Glyph, glyph};
use super::money;
use crate::ctx::Ctx;
use crate::fonts;
use crate::i18n::{num, s};
use crate::icons::{self, Icon};
use crate::rtl::Dir;
use crate::theme::{self, alpha, colors};
use crate::widgets::pitch::Pitch;
use crate::widgets::{self};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drop {
    Position,
    Age,
    Fee,
    Wage,
    Views,
}

/// The bar's own state: which dropdown is open and what is typed in it.
#[derive(Debug, Default)]
pub struct Ui {
    pub open: Option<Drop>,
    pub min_age: Option<String>,
    pub max_age: Option<String>,
    pub fee: Option<String>,
    pub wage: Option<String>,
    pub view_name: String,
}

#[derive(Clone, Debug)]
pub enum Message {
    Toggle(Drop),
    Close,
    Position(PositionSlot),
    MinAge(String),
    MaxAge(String),
    Fee(String),
    Wage(String),
    Commit,
    FeeUnknown(bool),
    WageUnknown(bool),
    Remove(CriterionKey),
    ClearAll,
    ClearSearch,
    ClearContext,
    ViewName(String),
    SaveView,
    ApplyView(String),
    DeleteView(String),
}

/// What the list does after a bar message.
pub enum Outcome {
    None,
    Criteria(PlayerCriteria),
    ClearAll,
    ClearSearch,
    ClearContext,
    SaveView(String),
    ApplyView(String),
    DeleteView(String),
}

/// `Math.max(0, Math.round(Number(v)))`, blank and not-a-number as no limit.
fn age_value(v: &str) -> Option<f64> {
    let t = v.trim();
    if t.is_empty() {
        return None;
    }
    let n = scoutreporter_core::util::js_number(t);
    n.is_finite().then(|| n.round().max(0.0))
}

impl Ui {
    /// Apply what is typed in the open dropdown.
    fn commit(&mut self, c: &PlayerCriteria) -> Option<PlayerCriteria> {
        let mut next = c.clone();
        if let Some(v) = self.min_age.take() {
            next.min_age = age_value(&v);
        }
        if let Some(v) = self.max_age.take() {
            next.max_age = age_value(&v);
        }
        if let Some(v) = self.fee.take() {
            let b = parse_budget_input(&v);
            if b.valid {
                next.max_fee = b.value;
            }
        }
        if let Some(v) = self.wage.take() {
            let b = parse_budget_input(&v);
            if b.valid {
                next.max_wage = b.value;
            }
        }
        (next != *c).then_some(next)
    }

    pub fn update(&mut self, msg: Message, c: &PlayerCriteria) -> Outcome {
        let changed = |n: PlayerCriteria| if n != *c { Outcome::Criteria(n) } else { Outcome::None };
        match msg {
            Message::Toggle(d) => {
                let committed = self.commit(c);
                self.open = if self.open == Some(d) { None } else { Some(d) };
                committed.map_or(Outcome::None, Outcome::Criteria)
            }
            Message::Close => {
                self.open = None;
                self.commit(c).map_or(Outcome::None, Outcome::Criteria)
            }
            Message::Position(slot) => {
                let mut n = c.clone();
                match n.positions.iter().position(|p| *p == slot) {
                    Some(i) => {
                        n.positions.remove(i);
                    }
                    None => n.positions.push(slot),
                }
                changed(n)
            }
            Message::MinAge(v) => {
                self.min_age = Some(v);
                Outcome::None
            }
            Message::MaxAge(v) => {
                self.max_age = Some(v);
                Outcome::None
            }
            Message::Fee(v) => {
                self.fee = Some(v);
                Outcome::None
            }
            Message::Wage(v) => {
                self.wage = Some(v);
                Outcome::None
            }
            Message::Commit => self.commit(c).map_or(Outcome::None, Outcome::Criteria),
            Message::FeeUnknown(on) => changed(PlayerCriteria { include_unknown_fee: on, ..c.clone() }),
            Message::WageUnknown(on) => changed(PlayerCriteria { include_unknown_wage: on, ..c.clone() }),
            Message::Remove(k) => changed(without_criterion(c, k)),
            Message::ClearAll => Outcome::ClearAll,
            Message::ClearSearch => Outcome::ClearSearch,
            Message::ClearContext => Outcome::ClearContext,
            Message::ViewName(v) => {
                self.view_name = v.chars().take(60).collect();
                Outcome::None
            }
            Message::SaveView => {
                let name = self.view_name.trim().to_string();
                if name.is_empty() {
                    return Outcome::None;
                }
                self.view_name.clear();
                Outcome::SaveView(name)
            }
            Message::ApplyView(q) => {
                self.open = None;
                Outcome::ApplyView(q)
            }
            Message::DeleteView(id) => Outcome::DeleteView(id),
        }
    }
}

/// A removable chip (CriteriaBar.tsx's Chip).
pub fn chip<'a, M: Clone + 'a>(label: String, on_remove: M, dir: Dir) -> Element<'a, M> {
    let x = button(icons::icon(Icon::X, 14.0).style(icons::muted)).padding(2).style(|t: &Theme, st| {
        let c = colors(t);
        let hovered = matches!(st, button::Status::Hovered | button::Status::Pressed);
        button::Style { background: hovered.then(|| Background::Color(alpha(c.ink, 0.1))), border: iced::border::rounded(999), text_color: c.ink, ..Default::default() }
    });
    container(dir.row([text(label).size(theme::SMALL).into(), x.on_press(on_remove).into()]).spacing(4).align_y(Alignment::Center))
        .padding(dir.pad(2.0, 4.0, 2.0, 10.0))
        .style(|t: &Theme| {
            let c = colors(t);
            container::Style { background: Some(alpha(c.series1, 0.1).into()), border: Border { color: alpha(c.series1, 0.5), width: 1.0, radius: 999.0.into() }, ..Default::default() }
        })
        .into()
}

/// The dropdown's button: series tint when its criterion is set.
fn drop_button<'a>(label: Element<'a, Message>, active: bool, d: Drop, dir: Dir) -> Element<'a, Message> {
    let content = dir.row([label, icons::icon(Icon::ChevronDown, 14.0).style(icons::muted).into()]).spacing(6).align_y(Alignment::Center);
    button(container(content).center_y(Length::Fill))
        .height(36)
        .padding([0, 10])
        .style(move |t: &Theme, st| {
            let c = colors(t);
            let hovered = matches!(st, button::Status::Hovered | button::Status::Pressed);
            let (bg, border) = if active { (alpha(c.series1, 0.1), alpha(c.series1, 0.7)) } else { (if hovered { c.paper } else { c.surface }, c.line) };
            button::Style { background: Some(bg.into()), text_color: c.ink, border: Border { color: border, width: 1.0, radius: theme::RADIUS.into() }, ..Default::default() }
        })
        .on_press(Message::Toggle(d))
        .into()
}

fn floating<'a>(content: impl Into<Element<'a, Message>>, width: f32) -> Element<'a, Message> {
    container(content).width(width).padding(12).style(theme::floating).into()
}

fn label_field<'a>(label: String, field: Element<'a, Message>) -> Element<'a, Message> {
    column![text(label).size(theme::TINY).style(theme::muted), field].spacing(4).into()
}

fn field<'a>(placeholder: &str, value: &str, on: fn(String) -> Message, dir: Dir) -> Element<'a, Message> {
    let i = text_input(placeholder, value).on_input(on).on_submit(Message::Commit).size(theme::SM).padding([5, 8]).style(theme::field);
    if dir.rtl { i.align_x(iced::alignment::Horizontal::Right).into() } else { i.into() }
}

fn check_line<'a>(checked: bool, label: Element<'a, Message>, on: Option<fn(bool) -> Message>, dir: Dir) -> Element<'a, Message> {
    let b = checkbox(checked).size(14).style(theme::check).on_toggle_maybe(on);
    dir.row([container(b).padding(iced::Padding { top: 2.0, ..Default::default() }).into(), label]).spacing(8).align_y(Alignment::Start).into()
}

/// The position picker: the pitch with a button per slot (left to right in every language).
fn position_panel<'a>(ctx: &'a Ctx, c: &PlayerCriteria) -> Element<'a, Message> {
    const W: f32 = 224.0;
    const H: f32 = W * 100.0 / 68.0;
    let mut layers: Vec<Element<'a, Message>> = vec![Pitch::<Message>::new(vec![]).view(W, H)];
    for slot in ALL_SLOTS {
        let selected = c.positions.contains(&slot);
        let (x, y) = slot.xy();
        let (bw, bh) = (W * 0.22, 28.0);
        let b = button(container(text(slot_label(slot)).size(theme::TINY).font(fonts::SEMIBOLD).wrapping(text::Wrapping::None)).center(Length::Fill))
            .width(bw)
            .height(bh)
            .padding(0)
            .style(move |t: &Theme, st| {
                let c = colors(t);
                let hovered = matches!(st, button::Status::Hovered | button::Status::Pressed);
                if selected {
                    button::Style { background: Some(c.accent.into()), text_color: c.on_accent, border: Border { color: iced::Color::WHITE, width: 1.5, radius: 2.0.into() }, ..Default::default() }
                } else {
                    button::Style { background: Some(c.surface.into()), text_color: c.ink, border: Border { color: if hovered { c.accent } else { c.line }, width: 1.0, radius: 2.0.into() }, ..Default::default() }
                }
            })
            .on_press(Message::Position(slot));
        layers.push(pin(b).x(x as f32 / 68.0 * W - bw / 2.0).y(y as f32 / 100.0 * H - bh / 2.0).into());
    }
    let legend = widgets::para_muted(ctx.tr.t("scouting.filters.position.legend"), ctx.dir).size(theme::TINY);
    floating(column![legend, iced::widget::Stack::with_children(layers).width(W).height(H)].spacing(8), W + 24.0)
}

#[allow(clippy::too_many_arguments)]
pub fn view<'a>(
    ctx: &'a Ctx,
    ui: &'a Ui,
    c: &'a PlayerCriteria,
    currency: &str,
    unknown: (usize, usize),
    shown: usize,
    total: usize,
    scope_note: String,
    views: &'a [SavedView],
    search: &str,
    context_chip: Option<String>,
) -> Element<'a, Message> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let t = |k: &str| tr.t(&format!("scouting.filters.{k}"));
    let amount = |n: Option<f64>| n.map(|n| money(tr, n, currency).replace(currency, "")).unwrap_or_default();
    let open = |d: Drop| ui.open == Some(d);

    // Position.
    let pos_label = if c.positions.is_empty() { t("position.any") } else { tr.f("scouting.filters.position.some", &[("count", num(c.positions.len() as f64))]) };
    let pos = drop_down(drop_button(text(pos_label).size(theme::SM).into(), !c.positions.is_empty(), Drop::Position, dir), position_panel(ctx, c), open(Drop::Position), Message::Close).rtl(dir.rtl);

    // Age.
    let fmt_age = |v: Option<f64>| v.map(scoutreporter_core::util::js_number_string).unwrap_or_default();
    let min = ui.min_age.clone().unwrap_or_else(|| fmt_age(c.min_age));
    let max = ui.max_age.clone().unwrap_or_else(|| fmt_age(c.max_age));
    let age_panel = floating(
        dir.row([label_field(t("age.min"), field("", &min, Message::MinAge, dir)), label_field(t("age.max"), field("", &max, Message::MaxAge, dir))]).spacing(8),
        208.0,
    );
    let age = drop_down(drop_button(text(t("age.label")).size(theme::SM).into(), c.min_age.is_some() || c.max_age.is_some(), Drop::Age, dir), age_panel, open(Drop::Age), Message::Close).rtl(dir.rtl);

    // Fee.
    let fee_text = ui.fee.clone().unwrap_or_else(|| amount(c.max_fee));
    let fee_panel = floating(
        column![
            label_field(tr.f("scouting.filters.fee.max", &[("currency", s(currency))]), field(&t("noLimit"), &fee_text, Message::Fee, dir)),
            widgets::para_muted(t("fee.hint"), dir).size(theme::TINY),
            check_line(
                c.include_unknown_fee,
                column![
                    widgets::para(tr.f("scouting.filters.fee.includeUnknown", &[("count", num(unknown.0 as f64))]), dir).size(theme::SMALL),
                    widgets::para_muted(t("fee.unknownHint"), dir).size(theme::TINY)
                ]
                .into(),
                c.max_fee.is_some().then_some(Message::FeeUnknown as fn(bool) -> Message),
                dir,
            ),
        ]
        .spacing(8),
        256.0,
    );
    let fee = drop_down(drop_button(text(t("fee.label")).size(theme::SM).into(), c.max_fee.is_some(), Drop::Fee, dir), fee_panel, open(Drop::Fee), Message::Close).rtl(dir.rtl);

    // Wage.
    let wage_text = ui.wage.clone().unwrap_or_else(|| amount(c.max_wage));
    let wage_panel = floating(
        column![
            label_field(tr.f("scouting.filters.wage.max", &[("currency", s(currency))]), field(&t("noLimit"), &wage_text, Message::Wage, dir)),
            check_line(
                c.include_unknown_wage,
                widgets::para(tr.f("scouting.filters.wage.includeUnknown", &[("count", num(unknown.1 as f64))]), dir).size(theme::SMALL).into(),
                c.max_wage.is_some().then_some(Message::WageUnknown as fn(bool) -> Message),
                dir,
            ),
        ]
        .spacing(8),
        256.0,
    );
    let wage = drop_down(drop_button(text(t("wage.label")).size(theme::SM).into(), c.max_wage.is_some(), Drop::Wage, dir), wage_panel, open(Drop::Wage), Message::Close).rtl(dir.rtl);

    // Saved filters.
    let list: Element<'a, Message> = if views.is_empty() {
        widgets::para_muted(t("views.empty"), dir).into()
    } else {
        column(views.iter().map(|v| {
            let name = button(text(v.name.clone()).size(theme::SM).wrapping(text::Wrapping::None).width(Length::Fill).align_x(dir.text_start()))
                .width(Length::Fill)
                .padding([6, 8])
                .style(theme::button_ghost)
                .on_press(Message::ApplyView(v.query.clone()));
            let del = button(icons::icon(Icon::Trash, 14.0).style(icons::muted)).padding(6).style(theme::button_red_ghost).on_press(Message::DeleteView(v.id.clone()));
            dir.row([name.into(), del.into()]).spacing(4).align_y(Alignment::Center).into()
        }))
        .into()
    };
    let name_input = text_input(&t("views.namePlaceholder"), &ui.view_name).on_input(Message::ViewName).on_submit(Message::SaveView).size(theme::SM).padding([5, 8]).style(theme::field);
    let save = crate::widgets::button::outline(t("views.save"), crate::widgets::button::Size::Sm).on_press_maybe((!ui.view_name.trim().is_empty()).then_some(Message::SaveView));
    let views_panel = floating(
        column![list, widgets::hr(), dir.row([name_input.into(), save.into()]).spacing(6).align_y(Alignment::Center), widgets::para_muted(t("views.hint"), dir).size(theme::TINY)].spacing(8),
        288.0,
    );
    let views_label: Element<'a, Message> = dir
        .row([glyph(Glyph::Bookmark, 16.0).into(), text(tr.f("scouting.filters.views.label", &[("count", num(views.len() as f64))])).size(theme::SM).into()])
        .spacing(6)
        .align_y(Alignment::Center)
        .into();
    let saved = drop_down(drop_button(views_label, false, Drop::Views, dir), views_panel, open(Drop::Views), Message::Close).at_end(true).rtl(dir.rtl);

    let sep: Element<'a, Message> = container(Space::new().width(1).height(24)).style(theme::divider).into();
    let buttons = wrap_row(vec![pos.into(), age.into(), fee.into(), wage.into(), sep, saved.into()], dir);

    // Count, scope and chips.
    let mut line: Vec<Element<'a, Message>> = vec![
        text(tr.f("scouting.filters.count", &[("shown", num(shown as f64)), ("total", num(total as f64))])).size(theme::SM).font(fonts::SEMIBOLD).into(),
        widgets::small(scope_note).into(),
    ];
    let active = active_criteria(c);
    let has_chips = !active.is_empty() || !search.is_empty() || context_chip.is_some();
    if has_chips {
        line.push(container(Space::new().width(1).height(16)).style(theme::divider).into());
    }
    for k in active {
        let label = chip_label(ctx, c, k, currency);
        line.push(chip(label, Message::Remove(k), dir));
    }
    if !search.is_empty() {
        line.push(chip(tr.f("scouting.list.nameChip", &[("query", s(search))]), Message::ClearSearch, dir));
    }
    if let Some(label) = context_chip {
        line.push(chip(label, Message::ClearContext, dir));
    }
    if has_chips {
        line.push(crate::widgets::button::link(t("clearAll")).on_press(Message::ClearAll).into());
    }
    column![buttons, wrap_row(line, dir)].spacing(8).into()
}

fn chip_label(ctx: &Ctx, c: &PlayerCriteria, k: CriterionKey, currency: &str) -> String {
    let tr = &ctx.tr;
    match k {
        CriterionKey::Positions => {
            tr.f("scouting.filters.chips.positions", &[("positions", s(c.positions.iter().map(|p| slot_label(*p)).collect::<Vec<_>>().join(", ")))])
        }
        CriterionKey::Age => {
            let range = match (c.min_age, c.max_age) {
                (Some(_), Some(_)) => "both",
                (Some(_), None) => "min",
                _ => "max",
            };
            tr.f("scouting.filters.chips.age", &[("range", s(range)), ("min", num(c.min_age.unwrap_or(0.0))), ("max", num(c.max_age.unwrap_or(0.0)))])
        }
        CriterionKey::Fee => tr.f(
            "scouting.filters.chips.fee",
            &[("amount", s(money(tr, c.max_fee.unwrap_or(0.0), currency))), ("unknown", s(if c.include_unknown_fee { "yes" } else { "no" }))],
        ),
        CriterionKey::Wage => tr.f(
            "scouting.filters.chips.wage",
            &[("amount", s(money(tr, c.max_wage.unwrap_or(0.0), currency))), ("unknown", s(if c.include_unknown_wage { "yes" } else { "no" }))],
        ),
    }
}
