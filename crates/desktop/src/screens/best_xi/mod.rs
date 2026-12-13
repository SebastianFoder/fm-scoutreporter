//! Best XI (BestXiClient.tsx): the strongest eleven from the scan's players for a formation, with
//! roles per position, current or full-potential scores and an optional budget. The solve
//! (`core::best_xi::solver`) runs on a worker thread; role scores are cached per import, profile
//! version, position, role and basis, so a formation or budget change only re-solves.
//!
//! Modules shared with Squad analysis: `formation` (the editor and saved formations), `pitch`
//! (the canvases), `basis`, `profiles`, `ui`.

pub mod basis;
pub mod compute;
pub mod formation;
pub mod menu;
pub mod pitch;
pub mod profiles;
#[cfg(test)]
pub mod testdata;
pub mod ui;

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use iced::keyboard::Key;
use iced::widget::{column, container, pick_list, responsive, scrollable, text, text_input};
use iced::{Alignment, Element, Length, Task};
use scoutreporter_core::best_xi::formations::slot_label;
use scoutreporter_core::best_xi::money::{Valuation, format_money, parse_budget_input};
use scoutreporter_core::best_xi::roles::{Role, resolve_role};

use self::basis::ScoreBasis;
use self::compute::{Outcome, PlayerIndex, ScoreCache, SolveInput, XiSettings, build_pool, solve};
use self::formation::{Change, Editor};
use self::pitch::{Lineup, LineupEntry};
use self::profiles::{Profiles, role_name};
use self::ui::{fixed, ltr};
use crate::ctx::Ctx;
use crate::icons::Icon;
use crate::datasets::PlayersData;
use crate::i18n::{num, s};
use crate::screens::players::panel::{self as player_panel, Panel, Scoring};
use crate::screens::{Action, Request, Route};
use crate::store::keys;
use crate::widgets::button::{Kind, Size};
use crate::widgets::{self, hr, notice, page, page_header, panel, rich};
use crate::{fonts, icons, theme, work};

/// Wait this long after typing a budget before solving.
const DEBOUNCE: Duration = Duration::from_millis(250);
/// The result table's narrowest width; narrower space scrolls it sideways.
const TABLE_MIN: f32 = 710.0;

/// What the worker keeps between solves: the index and role scores of one import and profile set.
#[derive(Default)]
struct Shared {
    key: (u64, u64),
    index: Option<Arc<PlayerIndex>>,
    scores: ScoreCache,
}

/// A solve's answer, with the import it was solved on.
#[derive(Debug)]
pub struct Solved {
    outcome: Outcome,
    data: Arc<PlayersData>,
    currency: String,
    unavailable: usize,
    unknown_fee: usize,
}

#[derive(Default)]
pub struct State {
    settings: XiSettings,
    /// Settings were read from the store.
    loaded: bool,
    editor: Editor,
    profiles: Profiles,
    shared: Arc<Mutex<Shared>>,
    solved: Option<Arc<Solved>>,
    busy: bool,
    /// Bumped per solve; an older answer is dropped.
    request: u64,
    typing: u64,
    /// The inputs of the last solve (import generation and profile version), to tell when to solve again.
    solved_for: Option<(u64, u64)>,
    /// The player side panel (a click on a player).
    panel: Panel,
}

#[derive(Clone, Debug)]
pub enum Message {
    MinBudget(String),
    MaxBudget(String),
    Settled(u64),
    Valuation(ValuationChoice),
    Basis(ScoreBasis),
    IncludeUnknown(bool),
    Reset,
    Editor(formation::Msg),
    Exclude(String),
    Allow(String),
    ClearExcluded,
    Solved(u64, Arc<Solved>),
    /// Show a player in the side panel.
    OpenPlayer(String),
    Panel(player_panel::Message),
    Go(Route),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValuationChoice(Valuation, String);

impl std::fmt::Display for ValuationChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}

const VALUATIONS: [(Valuation, &str); 3] = [(Valuation::Low, "bestXi.setup.valuations.low"), (Valuation::Mid, "bestXi.setup.valuations.mid"), (Valuation::High, "bestXi.setup.valuations.high")];

impl State {
    fn ensure_loaded(&mut self, ctx: &Ctx) {
        if !self.loaded {
            self.loaded = true;
            self.settings = XiSettings::from_json(ctx.store.get(keys::BEST_XI_SETTINGS));
        }
        self.profiles.refresh(ctx);
    }

    fn store(&self, ctx: &mut Ctx) {
        ctx.store.set_json(keys::BEST_XI_SETTINGS, &self.settings);
    }

    fn has_potential(ctx: &Ctx) -> bool {
        ctx.data.players.ca_models.is_some()
    }

    fn basis(&self, ctx: &Ctx) -> ScoreBasis {
        if self.settings.basis == ScoreBasis::Potential && Self::has_potential(ctx) { ScoreBasis::Potential } else { ScoreBasis::Current }
    }

    fn roles(&self) -> Vec<Role> {
        self.settings.slots.iter().map(|s| resolve_role(s.slot, &s.role, &self.profiles.list)).collect()
    }

    /// Solve on a worker thread; a newer solve supersedes this one.
    fn solve(&mut self, ctx: &Ctx) -> Task<Message> {
        let data = ctx.data.players.clone();
        self.solved_for = Some((ctx.data.generation, self.profiles.version));
        if data.is_empty() {
            self.solved = None;
            self.busy = false;
            return Task::none();
        }
        self.request += 1;
        self.busy = true;
        let req = self.request;
        let settings = self.settings.clone();
        let roles = self.roles();
        let potential = self.basis(ctx) == ScoreBasis::Potential;
        let key = (ctx.data.generation, self.profiles.version);
        let shared = self.shared.clone();
        work::blocking(move || {
            let started = Instant::now();
            let (min, max) = (parse_budget_input(&settings.min_budget), parse_budget_input(&settings.max_budget));
            let budget_active = (min.value.is_some() || max.value.is_some()) && min.valid && max.valid;
            let mut sh = shared.lock().unwrap_or_else(|e| e.into_inner());
            if sh.key != key {
                *sh = Shared { key, ..Default::default() };
            }
            let index = sh.index.get_or_insert_with(|| Arc::new(PlayerIndex::new(&data.players))).clone();
            let excluded: HashSet<&str> = settings.excluded.iter().map(String::as_str).collect();
            let pool = build_pool(&index, &data.players, &excluded, budget_active, settings.include_unknown_fee);
            let input = SolveInput {
                players: &data.players,
                index: &index,
                pool: &pool,
                slots: &settings.slots,
                roles: &roles,
                potential,
                valuation: settings.valuation,
                min_budget: min.value,
                max_budget: max.value,
            };
            let outcome = solve(&input, &mut sh.scores);
            eprintln!("[timing] best xi solve: {:.0} ms ({} players)", started.elapsed().as_secs_f64() * 1000.0, data.len());
            let solved = Solved { outcome, currency: index.currency.clone(), unavailable: pool.unavailable, unknown_fee: pool.unknown_fee, data };
            Message::Solved(req, Arc::new(solved))
        })
    }

    /// A setting changed: store it and solve again.
    fn changed(&mut self, ctx: &mut Ctx) -> Task<Message> {
        self.store(ctx);
        self.solve(ctx)
    }

    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        self.ensure_loaded(ctx);
        match msg {
            Message::MinBudget(v) | Message::MaxBudget(v) if v.chars().count() > 40 => {
                let _ = v;
                Action::none()
            }
            Message::MinBudget(v) => {
                self.settings.min_budget = v;
                self.settle(ctx)
            }
            Message::MaxBudget(v) => {
                self.settings.max_budget = v;
                self.settle(ctx)
            }
            Message::Settled(t) if t == self.typing => self.solve(ctx).into(),
            Message::Settled(_) => Action::none(),
            Message::Valuation(v) => {
                self.settings.valuation = v.0;
                self.changed(ctx).into()
            }
            Message::Basis(b) => {
                self.settings.basis = b;
                self.changed(ctx).into()
            }
            Message::IncludeUnknown(on) => {
                self.settings.include_unknown_fee = on;
                self.changed(ctx).into()
            }
            Message::Reset => {
                self.settings = XiSettings::default();
                self.changed(ctx).into()
            }
            Message::Editor(m) => match self.editor.update(m, &self.settings.slots, ctx) {
                Change::Slots(slots) => {
                    self.settings.slots = slots;
                    self.changed(ctx).into()
                }
                Change::GoPlayers => Action::request(Request::Navigate(Route::Players)),
                Change::ScrollMenu(y) => Change::scroll_task(y).into(),
                Change::None => Action::none(),
            },
            Message::Exclude(id) => {
                if !self.settings.excluded.contains(&id) {
                    self.settings.excluded.push(id);
                }
                self.changed(ctx).into()
            }
            Message::Allow(id) => {
                self.settings.excluded.retain(|x| *x != id);
                self.changed(ctx).into()
            }
            Message::ClearExcluded => {
                self.settings.excluded.clear();
                self.changed(ctx).into()
            }
            Message::Solved(req, solved) => {
                if req == self.request {
                    self.busy = false;
                    self.solved = Some(solved);
                }
                Action::none()
            }
            Message::OpenPlayer(id) => Action::task(self.panel.open(id, Scoring::Fm27)),
            Message::Panel(m) => self.panel.update(m).map(Message::Panel),
            Message::Go(r) => Action::request(Request::Navigate(r)),
        }
    }

    /// Store the typed budget, and solve once typing has paused.
    fn settle(&mut self, ctx: &mut Ctx) -> Action<Message> {
        self.store(ctx);
        self.typing += 1;
        let t = self.typing;
        work::blocking(move || {
            std::thread::sleep(DEBOUNCE);
            Message::Settled(t)
        })
        .into()
    }

    /// New datasets were loaded (a new scan: excluded players are cleared, as after an import).
    pub fn datasets_changed(&mut self, ctx: &Ctx) -> Task<Message> {
        self.ensure_loaded(ctx);
        self.panel.datasets_changed(ctx);
        if !self.settings.excluded.is_empty() && self.solved_for.is_some_and(|(g, _)| g != ctx.data.generation) {
            self.settings.excluded.clear();
        }
        self.solve(ctx)
    }

    /// The screen is shown: solve again if the weight profiles changed meanwhile.
    pub fn shown(&mut self, ctx: &Ctx) -> Task<Message> {
        self.ensure_loaded(ctx);
        if self.solved_for != Some((ctx.data.generation, self.profiles.version)) { self.solve(ctx) } else { Task::none() }
    }

    /// Keys no text field took: the formation editor's.
    pub fn key(&mut self, key: &Key, ctx: &mut Ctx) -> Task<Message> {
        self.ensure_loaded(ctx);
        // Escape closes the player panel first.
        if self.panel.key(key) {
            return Task::none();
        }
        match self.editor.key(key, &self.settings.slots, ctx) {
            Some(Change::Slots(slots)) => {
                self.settings.slots = slots;
                self.changed(ctx)
            }
            Some(Change::ScrollMenu(y)) => Change::scroll_task(y),
            _ => Task::none(),
        }
    }

    /// The outcome as text, for comparing with the Electron app (test automation `dump`).
    pub fn describe(&self, ctx: &Ctx) -> String {
        let Some(s) = &self.solved else { return "no outcome".into() };
        let money = |n: f64| format_money(n, &s.currency, None);
        let mut out = format!("unavailable {} unknown fee {}\n", s.unavailable, s.unknown_fee);
        match &s.outcome {
            Outcome::Ok { picks, total_score, total_cost, optimal, gap } => {
                let wages: f64 = picks.iter().map(|p| p.wage.unwrap_or(0.0)).sum();
                out += &format!("average {:.2} total {:.1} cost {} wages {} optimal {optimal} gap {gap:.2}\n", total_score / picks.len() as f64, total_score, money(*total_cost), money(wages));
                for p in picks {
                    let raw = &s.data.players[p.player].raw;
                    out += &format!("{} | {} | {} | {:.1} | {}{}\n", p.setting.spot.as_str(), raw.player, role_name(&ctx.tr, &p.role), p.score, money(p.cost), if p.fee_unknown { " (unknown)" } else { "" });
                }
            }
            Outcome::Slots { unfilled } => out += &format!("slots: {:?}\n", unfilled.iter().map(|u| u.spot.as_str()).collect::<Vec<_>>()),
            Outcome::Budget { range } => out += &format!("budget: {:?}\n", range.map(|(a, b)| (money(a), money(b)))),
        }
        out
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        if ctx.data.players.is_empty() {
            return self.page(ctx, None);
        }
        // The website's layout follows the window's width (Tailwind's lg and xl breakpoints).
        let screen = responsive(move |size| self.page(ctx, Some(size.width)));
        self.panel.view(ctx, screen, Message::Panel)
    }

    /// The page for a window `width` px wide (None: no import).
    fn page<'a>(&'a self, ctx: &'a Ctx, width: Option<f32>) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let back: Element<'a, Message> = ui::icon_button(if dir.rtl { Icon::ArrowRight } else { Icon::ArrowLeft }, tr.t("fm.terms.players"), Kind::Outline, Size::Md, dir)
            .on_press(Message::Go(Route::Players))
            .into();
        let header = page_header(tr.t("fm.terms.bestXi"), Some(widgets::para_muted(tr.t("bestXi.intro"), dir).size(theme::TEXT).into()), Some(back), dir);
        let mut col = column![header].spacing(20).width(Length::Fill);
        let Some(width) = width else {
            let empty = rich::muted(tr.parts("bestXi.noImport.desktop", &[]), vec![], ctx.colors(), theme::SM, dir);
            col = col.push(panel(container(empty).center_x(Length::Fill)).padding([40, 24]));
            return page(col, 1280.0);
        };
        let results = container(self.results(ctx, width >= ui::XL)).width(Length::Fill);
        col = if width >= ui::LG {
            let setup = container(self.setup(ctx)).width(Length::Fixed(ui::SETUP_W));
            col.push(dir.row([setup.into(), results.into()]).spacing(20).align_y(Alignment::Start))
        } else {
            col.push(column![self.setup(ctx), results].spacing(20))
        };
        page(col, 1280.0)
    }

    fn currency(&self) -> &str {
        self.solved.as_ref().map_or("€", |s| s.currency.as_str())
    }

    fn setup<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let currency = self.currency();
        let (min, max) = (parse_budget_input(&self.settings.min_budget), parse_budget_input(&self.settings.max_budget));
        let budget = |label: String, value: &'a str, placeholder: String, on: fn(String) -> Message| -> Element<'a, Message> {
            let input = text_input(&placeholder, value).on_input(on).size(theme::SM).padding([7, 10]).width(Length::Fill).style(theme::field);
            ui::labelled(label, input, dir)
        };
        let budgets = dir
            .row([
                budget(tr.f("bestXi.setup.minBudget", &[("currency", s(currency))]), &self.settings.min_budget, tr.t("bestXi.setup.noMinimum"), Message::MinBudget),
                budget(tr.f("bestXi.setup.maxBudget", &[("currency", s(currency))]), &self.settings.max_budget, tr.t("bestXi.setup.noLimit"), Message::MaxBudget),
            ])
            .spacing(12);
        let budget_hint: Element<'a, Message> = if !min.valid || !max.valid {
            text(tr.t("bestXi.setup.budgetInvalid")).size(theme::TINY).style(theme::red_text).width(Length::Fill).align_x(dir.text_start()).into()
        } else {
            ui::muted_line(tr.t("bestXi.setup.budgetHint"), theme::TINY, dir)
        };
        let choices: Vec<ValuationChoice> = VALUATIONS.iter().map(|(v, k)| ValuationChoice(*v, tr.t(k))).collect();
        let chosen = choices.iter().find(|c| c.0 == self.settings.valuation).cloned();
        let valuation = pick_list(choices, chosen, Message::Valuation).text_size(theme::SM).padding([7, 10]).width(Length::Fill).style(theme::select).menu_style(theme::menu);
        let unknown = self.solved.as_ref().map_or(0, |s| s.unknown_fee);
        let include = ui::check(
            self.settings.include_unknown_fee,
            tr.f("bestXi.setup.includeUnknownFee", &[("count", num(unknown as f64))]),
            tr.f("bestXi.setup.includeUnknownFeeHint", &[("amount", s(ltr(&ui::money(ctx, 0.0, currency), dir)))]),
            Message::IncludeUnknown,
            dir,
        );
        let reset: Element<'a, Message> = ui::icon_button(Icon::RotateCcw, tr.t("bestXi.setup.reset"), Kind::Ghost, Size::Sm, dir).on_press(Message::Reset).into();
        let body = column![
            column![budgets, budget_hint].spacing(6),
            ui::labelled(tr.t("bestXi.setup.valuation"), valuation, dir),
            basis::toggle(ctx, self.basis(ctx), Message::Basis, Self::has_potential(ctx), "Hidden Attributes"),
            include,
        ]
        .spacing(14)
        .padding([14, 16]);
        let editor = container(self.editor.view(ctx, &self.settings.slots, &self.profiles.list, Message::Editor, 288.0)).padding([14, 16]);
        panel(column![ui::panel_head(tr.t("bestXi.setup.title"), vec![], Some(reset), dir), body, hr(), editor]).into()
    }

    fn results<'a>(&'a self, ctx: &'a Ctx, wide: bool) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let currency = self.currency();
        let money = |n: f64| ltr(&ui::money(ctx, n, currency), dir);
        let (min, max) = (parse_budget_input(&self.settings.min_budget), parse_budget_input(&self.settings.max_budget));
        let budget_active = (min.value.is_some() || max.value.is_some()) && min.valid && max.valid;
        let cross = matches!((min.value, max.value), (Some(a), Some(b)) if a > b);
        let mut col = column![].spacing(16).width(Length::Fill);
        if self.busy {
            let key = if self.solved.is_some() { "desktop.growth.updating" } else { "common.loading" };
            col = col.push(ui::muted_line(tr.t(key), theme::SMALL, dir));
        }
        if cross {
            col = col.push(notice::notice(
                tr.t("bestXi.notices.budgetsCross.title"),
                tr.f("bestXi.notices.budgetsCross.body", &[("min", s(money(min.value.unwrap_or(0.0)))), ("max", s(money(max.value.unwrap_or(0.0))))]),
                dir,
            ));
        }
        let unknown = self.solved.as_ref().map_or(0, |s| s.unknown_fee);
        match self.solved.as_ref().map(|s| &s.outcome) {
            Some(Outcome::Slots { unfilled }) => {
                let mut positions: Vec<String> = Vec::new();
                for u in unfilled {
                    let p = ltr(slot_label(u.slot), dir);
                    if !positions.contains(&p) {
                        positions.push(p);
                    }
                }
                let mut body = tr.f("bestXi.notices.slots.body", &[("positions", s(positions.join(", ")))]);
                if !self.settings.excluded.is_empty() || (budget_active && !self.settings.include_unknown_fee && unknown > 0) {
                    body.push(' ');
                    body.push_str(&tr.t("bestXi.notices.slots.leftOut"));
                }
                col = col.push(notice::notice(tr.t("bestXi.notices.slots.title"), body, dir));
            }
            Some(Outcome::Budget { range }) if !cross => {
                let body = match range {
                    Some((a, b)) => tr.f("bestXi.notices.budget.range", &[("min", s(money(*a))), ("max", s(money(*b)))]),
                    None => tr.t("bestXi.notices.budget.wider"),
                };
                col = col.push(notice::notice(tr.t("bestXi.notices.budget.title"), body, dir));
            }
            Some(Outcome::Ok { .. }) => {
                if let Some(s) = &self.solved {
                    col = col.push(self.result_panel(ctx, s, min.value, max.value, wide));
                }
            }
            _ => {}
        }
        if !self.settings.excluded.is_empty() {
            let players = &ctx.data.players;
            let ids: HashSet<&str> = self.settings.excluded.iter().map(String::as_str).collect();
            let mut chips: Vec<Element<'a, Message>> = vec![text(tr.t("bestXi.excluded.label")).size(theme::SM).style(theme::muted).into()];
            for p in players.players.iter().filter(|p| ids.contains(p.raw.unique_id.as_str())) {
                let chip = iced::widget::button(
                    dir.row([text(p.raw.player.clone()).size(theme::SMALL).into(), ui::icon(Icon::X, 14.0).style(icons::muted).into()]).spacing(4).align_y(Alignment::Center),
                )
                .padding([4, 8])
                .style(theme::button_outline)
                .on_press(Message::Allow(p.raw.unique_id.clone()));
                chips.push(ui::tip(chip, tr.t("bestXi.excluded.allowAgain")));
            }
            chips.push(crate::widgets::button::link(tr.t("bestXi.excluded.clearAll")).on_press(Message::ClearExcluded).into());
            col = col.push(dir.row(chips).spacing(6).align_y(Alignment::Center).wrap());
        }
        let mut foot = tr.t("bestXi.footnote");
        let unavailable = self.solved.as_ref().map_or(0, |s| s.unavailable);
        if unavailable > 0 {
            foot.push(' ');
            foot.push_str(&tr.f("bestXi.unpriced", &[("count", num(unavailable as f64))]));
        }
        if budget_active && unknown > 0 {
            let key = if self.settings.include_unknown_fee { "bestXi.unknownFeeIncluded" } else { "bestXi.unknownFeeLeftOut" };
            foot.push(' ');
            foot.push_str(&tr.f(key, &[("count", num(unknown as f64))]));
        }
        col.push(container(ui::muted_line(foot, theme::SMALL, dir)).max_width(768)).into()
    }

    fn result_panel<'a>(&'a self, ctx: &'a Ctx, solved: &'a Solved, min: Option<f64>, max: Option<f64>, wide: bool) -> Element<'a, Message> {
        let Outcome::Ok { picks, total_score, total_cost, optimal, gap } = &solved.outcome else { return column![].into() };
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let currency = solved.currency.as_str();
        let plain = |n: f64| ui::money(ctx, n, currency);
        let money = |n: f64| ltr(&plain(n), dir);
        let players = &solved.data.players;
        let wages: f64 = picks.iter().map(|p| p.wage.unwrap_or(0.0)).sum();
        let unknown_wages = picks.iter().filter(|p| p.wage.is_none()).count();
        let unknown_fees = picks.iter().filter(|p| p.fee_unknown).count();
        let budget = match (min, max) {
            (Some(_), Some(_)) => "range",
            (None, Some(_)) => "max",
            (Some(_), None) => "min",
            (None, None) => "none",
        };
        let basis = self.basis(ctx);
        let summary = tr.parts(
            "bestXi.result.summary",
            &[
                ("average", s(fixed(tr, total_score / picks.len() as f64, 2))),
                ("basis", s(basis.as_str())),
                ("cost", s(money(*total_cost))),
                ("budget", s(budget)),
                ("min", s(min.map(money).unwrap_or_default())),
                ("max", s(max.map(money).unwrap_or_default())),
                ("wages", s(money(wages))),
                ("unknownWages", num(unknown_wages as f64)),
            ],
        );
        let c = ctx.colors();
        let summary = ui::styled(summary, &[("b", fonts::SEMIBOLD, theme::SM, c.ink)], (fonts::REGULAR, theme::SM, c.muted), dir);
        let mut head: Vec<Element<'a, Message>> = vec![container(summary).width(Length::Fill).align_x(dir.start()).into()];
        if unknown_fees > 0 {
            head.push(text(tr.f("bestXi.result.unknownFees", &[("count", num(unknown_fees as f64))])).size(theme::SMALL).font(fonts::SEMIBOLD).width(Length::Fill).align_x(dir.text_start()).into());
        }
        if !optimal {
            head.push(ui::muted_line(tr.f("bestXi.result.notOptimal", &[("gap", s(fixed(tr, *gap, 2))), ("total", s(fixed(tr, *total_score, 1)))]), theme::SMALL, dir));
        }

        let entries = picks
            .iter()
            .map(|p| {
                let full = &players[p.player].raw.player;
                let title = tr.f(
                    "bestXi.pitch.entryTitle",
                    &[("name", s(full.clone())), ("spot", s(p.setting.spot.as_str())), ("position", s(slot_label(p.setting.slot))), ("score", s(fixed(tr, p.score, 1)))],
                );
                LineupEntry { spot: p.setting.spot, name: Some(ui::last_name(full).to_string()), sub: format!("{} {}", p.setting.spot.as_str(), fixed(tr, p.score, 1)), title }
            })
            .collect();
        let lineup = Lineup { entries, nobody: tr.t("bestXi.pitch.nobody") }.view(344.0);

        // The table scrolls sideways when the space left is narrower than it needs (overflow-x-auto).
        let table = responsive(move |size| {
            let w = size.width.max(TABLE_MIN);
            let t = self.table(ctx, solved, Length::Fixed(w));
            if w > size.width + 0.5 {
                let bar = scrollable::Scrollbar::new().width(6).scroller_width(6).spacing(2);
                let s = scrollable(t).direction(scrollable::Direction::Horizontal(bar)).style(theme::scrollbars);
                // Right to left the table starts at the right end.
                if ctx.dir.rtl { s.anchor_right().into() } else { s.into() }
            } else {
                t
            }
        })
        .height(Length::Shrink);

        // From 1280 px wide the pitch stands beside the table, else above it (xl:flex-row).
        let head = ui::panel_head(tr.t("bestXi.result.title"), head, None, dir);
        let body: Element<'a, Message> = if wide {
            let pitch_box = container(lineup).padding(16).width(Length::Fixed(376.0)).center_x(Length::Fixed(376.0));
            let divider = container(iced::widget::space()).width(1).height(Length::Fill).style(theme::divider);
            dir.row([pitch_box.into(), divider.into(), container(table).width(Length::Fill).into()]).height(Length::Shrink).into()
        } else {
            column![container(lineup).padding(16).center_x(Length::Fill), hr(), table].into()
        };
        panel(column![head, body]).into()
    }

    /// The eleven as a table `width` wide: Pos, Player, Age, Role, Score, Value, Counted, Wage, exclude.
    fn table<'a>(&'a self, ctx: &'a Ctx, solved: &'a Solved, width: Length) -> Element<'a, Message> {
        let Outcome::Ok { picks, total_score, total_cost, .. } = &solved.outcome else { return column![].into() };
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let currency = solved.currency.as_str();
        let plain = |n: f64| ui::money(ctx, n, currency);
        let money = |n: f64| ltr(&plain(n), dir);
        let players = &solved.data.players;
        let wages: f64 = picks.iter().map(|p| p.wage.unwrap_or(0.0)).sum();
        let valuation = match self.settings.valuation {
            Valuation::Low => "low",
            Valuation::Mid => "mid",
            Valuation::High => "high",
        };
        let widths = [Length::Fixed(52.0), Length::FillPortion(3), Length::Fixed(40.0), Length::FillPortion(2), Length::Fixed(54.0), Length::Fixed(96.0), Length::Fixed(76.0), Length::Fixed(92.0), Length::Fixed(36.0)];
        let ends = [false, false, true, false, true, true, true, true, true];
        let cell = |i: usize, e: Element<'a, Message>| -> Element<'a, Message> {
            container(e).width(widths[i]).padding([6, 8]).align_x(if ends[i] { dir.end() } else { dir.start() }).into()
        };
        let th = |i: usize, label: String, title: Option<String>| -> Element<'a, Message> {
            let t: Element<'a, Message> = ui::th(label).into();
            cell(i, match title {
                Some(tt) => ui::tip(t, tt),
                None => t,
            })
        };
        let header = dir.row([
            th(0, tr.t("bestXi.result.columns.pos"), None),
            th(1, tr.t("fm.terms.player"), None),
            th(2, tr.t("fm.terms.age"), None),
            th(3, tr.t("fm.terms.role"), None),
            th(4, tr.t("bestXi.result.columns.score"), Some(tr.t("bestXi.result.columns.scoreTitle"))),
            th(5, tr.t("fm.terms.value"), Some(tr.t("bestXi.result.columns.valueTitle"))),
            th(6, tr.t("bestXi.result.columns.counted"), Some(tr.f("bestXi.result.columns.countedTitle", &[("valuation", s(valuation))]))),
            th(7, tr.t("fm.terms.wage"), None),
            cell(8, text("").into()),
        ]);
        let mut table = column![container(header).style(theme::table_header).width(Length::Fill), hr()].width(width);
        for pick in picks {
            let raw = &players[pick.player].raw;
            let small = |t: String| -> Element<'a, Message> { text(t).size(theme::SMALL).style(theme::muted).wrapping(text::Wrapping::None).into() };
            let counted: Element<'a, Message> = if pick.fee_unknown {
                ui::tip(text(tr.t("bestXi.result.feeUnknown")).size(theme::SMALL).font(fonts::SEMIBOLD).style(theme::muted), tr.t("bestXi.result.feeUnknownTitle"))
            } else if raw.free_agent == Some(true) {
                ui::tip(text(plain(0.0)).size(theme::SM), tr.t("bestXi.result.freeAgentTitle"))
            } else {
                text(plain(pick.cost)).size(theme::SM).wrapping(text::Wrapping::None).into()
            };
            let who = column![ui::name_link(raw.player.clone(), theme::SM, Message::OpenPlayer(raw.unique_id.clone())), small(ltr(&raw.position, dir))].spacing(1);
            let exclude = ui::tip(ui::icon_only(Icon::X, Kind::Ghost, Size::Sm).on_press(Message::Exclude(raw.unique_id.clone())), tr.t("bestXi.result.excludeTitle"));
            let r = dir
                .row([
                    cell(0, ui::tip(text(pick.setting.spot.as_str()).size(theme::SM), slot_label(pick.setting.slot).to_string())),
                    cell(1, who.into()),
                    cell(2, text(tr.int(raw.age as f64)).size(theme::SM).into()),
                    cell(3, text(role_name(tr, &pick.role)).size(theme::SMALL).style(theme::muted).into()),
                    cell(4, text(fixed(tr, pick.score, 1)).size(theme::SM).font(fonts::BOLD).into()),
                    cell(5, small(raw.transfer_value_range.clone().filter(|v| !v.is_empty()).unwrap_or_else(|| "\u{2013}".into()))),
                    cell(6, counted),
                    cell(7, small(raw.wage.clone().filter(|v| !v.is_empty()).unwrap_or_else(|| "\u{2013}".into()))),
                    container(exclude).width(widths[8]).padding([2, 0]).align_x(dir.end()).into(),
                ])
                .align_y(Alignment::Center);
            table = table.push(r).push(hr());
        }
        let strong = |t: String| -> Element<'a, Message> { text(t).size(theme::SM).font(fonts::SEMIBOLD).wrapping(text::Wrapping::None).into() };
        let total_label = container(strong(tr.t("bestXi.result.total"))).padding([8, 8]).width(Length::Fill).align_x(dir.start());
        let foot = dir.row([
            total_label.into(),
            cell(4, strong(fixed(tr, *total_score, 1))),
            cell(5, text("").into()),
            cell(6, strong(plain(*total_cost))),
            cell(7, strong(tr.f("bestXi.result.perWeek", &[("amount", s(money(wages)))]))),
            cell(8, text("").into()),
        ]);
        table.push(foot).into()
    }
}
