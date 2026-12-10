//! Squad analysis (SquadClient.tsx): your club's players from the scan, for a formation and roles,
//! as two elevens with each position's health, the depth chart, the rest of the squad, upgrades
//! from the scan's other players, and one trial signing ("Try in squad", undo). The analysis
//! (`core::squad::analysis`) runs on a worker thread; the scouting pool and its role scores are
//! kept between runs, so a trial or an undo only re-analyses the squad.

pub mod bits;
pub mod compute;
pub mod depth;
pub mod overview;
pub mod rest;
pub mod trial;
pub mod upgrades;

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use iced::keyboard::Key;
use iced::widget::{column, container, responsive};
use iced::{Alignment, Element, Length, Task};
use scoutreporter_core::best_xi::formations::slot_label;
use scoutreporter_core::best_xi::roles::{Role, resolve_role};
use scoutreporter_core::url_params::UrlParams;

use self::compute::{ScoutPool, SquadComputed, SquadInput, SquadSettings, compute};
use crate::ctx::Ctx;
use crate::icons::Icon;
use crate::datasets::PlayersData;
use crate::i18n::num;
use crate::screens::best_xi::basis::{self, ScoreBasis};
use crate::screens::best_xi::formation::{self, Change, Editor};
use crate::screens::best_xi::profiles::Profiles;
use crate::screens::best_xi::ui::{self, ltr};
use crate::screens::players::panel::{self as player_panel, Panel, Scoring};
use crate::screens::{Action, Request, Route};
use crate::store::keys;
use crate::widgets::button::{Kind, Size};
use crate::widgets::{self, hr, notice, page, page_header, panel, rich};
use crate::{theme, work};

/// The eleven on the overview's pitch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shown {
    #[default]
    First,
    Second,
}

#[derive(Default)]
pub struct State {
    settings: SquadSettings,
    loaded: bool,
    editor: Editor,
    profiles: Profiles,
    trial_id: Option<String>,
    shown: Shown,
    focus: Option<usize>,
    /// Rest-of-squad groups unfolded.
    open: HashSet<&'static str>,
    pool: Arc<Mutex<ScoutPool>>,
    computed: Option<Arc<SquadComputed>>,
    busy: bool,
    request: u64,
    computed_for: Option<(u64, u64)>,
    /// The player side panel (a click on a player).
    panel: Panel,
}

#[derive(Clone, Debug)]
pub enum Message {
    Basis(ScoreBasis),
    IncludeLoans(bool),
    Reset,
    Editor(formation::Msg),
    Shown(Shown),
    Focus(usize),
    ClearFocus,
    ToggleGroup(&'static str),
    /// Try a scouted player (again: undo).
    Try(String),
    Undo,
    FindTargets(usize),
    Compare(usize, String),
    Computed(u64, Arc<SquadComputed>),
    /// Show a player in the side panel.
    OpenPlayer(String),
    Panel(player_panel::Message),
    Go(Route),
}

fn squad(ctx: &Ctx) -> Option<Arc<PlayersData>> {
    ctx.data.squad.clone().filter(|s| !s.is_empty())
}

impl State {
    fn ensure_loaded(&mut self, ctx: &Ctx) {
        if !self.loaded {
            self.loaded = true;
            self.settings = SquadSettings::from_json(ctx.store.get(keys::SQUAD_ANALYSIS_SETTINGS));
        }
        self.profiles.refresh(ctx);
    }

    fn has_potential(ctx: &Ctx) -> bool {
        ctx.data.squad.as_ref().is_some_and(|s| s.ca_models.is_some())
    }

    fn basis(&self, ctx: &Ctx) -> ScoreBasis {
        if self.settings.basis == ScoreBasis::Potential && Self::has_potential(ctx) { ScoreBasis::Potential } else { ScoreBasis::Current }
    }

    fn roles(&self) -> Vec<Role> {
        self.settings.slots.iter().map(|s| resolve_role(s.slot, &s.role, &self.profiles.list)).collect()
    }

    /// Analyse on a worker thread; a newer run supersedes this one.
    fn compute(&mut self, ctx: &Ctx) -> Task<Message> {
        self.computed_for = Some((ctx.data.generation, self.profiles.version));
        let Some(sq) = squad(ctx) else {
            self.computed = None;
            self.busy = false;
            return Task::none();
        };
        if self.focus.is_some_and(|f| f >= self.settings.slots.len()) {
            self.focus = None;
        }
        self.request += 1;
        self.busy = true;
        let req = self.request;
        let input = SquadInput {
            squad: sq,
            scouting: ctx.data.players.clone(),
            settings: self.settings.clone(),
            roles: self.roles(),
            potential_basis: self.basis(ctx) == ScoreBasis::Potential,
            trial_id: self.trial_id.clone(),
            generation: ctx.data.generation,
            profiles_version: self.profiles.version,
        };
        let pool = self.pool.clone();
        work::blocking(move || {
            let started = Instant::now();
            let mut pool = pool.lock().unwrap_or_else(|e| e.into_inner());
            let result = compute(input, &mut pool);
            eprintln!(
                "[timing] squad analysis: {:.0} ms ({} in squad, {} scouted{})",
                started.elapsed().as_secs_f64() * 1000.0,
                result.squad.len(),
                result.scouting.len(),
                if result.trial.is_some() { ", with a trial" } else { "" }
            );
            Message::Computed(req, Arc::new(result))
        })
    }

    fn changed(&mut self, ctx: &mut Ctx) -> Task<Message> {
        ctx.store.set_json(keys::SQUAD_ANALYSIS_SETTINGS, &self.settings);
        self.compute(ctx)
    }

    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        self.ensure_loaded(ctx);
        match msg {
            Message::Basis(b) => {
                self.settings.basis = b;
                self.changed(ctx).into()
            }
            Message::IncludeLoans(on) => {
                self.settings.include_loans = on;
                self.changed(ctx).into()
            }
            Message::Reset => {
                self.settings = SquadSettings::default();
                self.changed(ctx).into()
            }
            Message::Editor(m) => match self.editor.update(m, &self.settings.slots, ctx) {
                Change::Slots(slots) => {
                    self.settings.slots = slots;
                    self.focus = None;
                    self.changed(ctx).into()
                }
                Change::GoPlayers => Action::request(Request::Navigate(Route::Players)),
                Change::ScrollMenu(y) => Change::scroll_task(y).into(),
                Change::None => Action::none(),
            },
            Message::Shown(s) => {
                self.shown = s;
                Action::none()
            }
            Message::Focus(i) => {
                self.focus = if self.focus == Some(i) { None } else { Some(i) };
                Action::none()
            }
            Message::ClearFocus => {
                self.focus = None;
                Action::none()
            }
            Message::ToggleGroup(g) => {
                if !self.open.remove(g) {
                    self.open.insert(g);
                }
                Action::none()
            }
            Message::Try(id) => {
                self.trial_id = if self.trial_id.as_deref() == Some(id.as_str()) { None } else { Some(id) };
                let task = self.compute(ctx);
                // Scroll up to the trial, as the website does.
                let top = iced::widget::operation::scroll_to(iced::widget::Id::new(widgets::PAGE_ID), iced::widget::operation::AbsoluteOffset { x: None, y: Some(0.0) });
                Action::task(Task::batch([task, top]))
            }
            Message::Undo => {
                self.trial_id = None;
                self.compute(ctx).into()
            }
            Message::FindTargets(k) => {
                let Some(c) = &self.computed else { return Action::none() };
                let Some(u) = c.upgrades.as_ref().and_then(|u| u.get(k)) else { return Action::none() };
                let i = u.indices[0];
                // `targetSearchHref`: the slot's natural position, its role, the starter as the reference.
                let slot = c.slots[i].slot.as_str();
                let mut q = UrlParams::new();
                q.set("pos", slot);
                q.set("slot", slot);
                q.set("role", &c.roles[i].id);
                if let Some(st) = &u.starter {
                    q.set("ref", &st.id);
                }
                Action::request(Request::PlayersSearch(q.to_string()))
            }
            Message::Compare(k, id) => {
                let Some(c) = &self.computed else { return Action::none() };
                let Some(u) = c.upgrades.as_ref().and_then(|u| u.get(k)) else { return Action::none() };
                let Some(st) = &u.starter else { return Action::none() };
                let i = u.indices[0];
                // `compareHref`: the starter and the candidate on the slot's role, the starter as the reference.
                let mut q = UrlParams::new();
                q.set("ids", &format!("{},{id}", st.id));
                q.set("slot", c.slots[i].slot.as_str());
                q.set("role", &c.roles[i].id);
                q.set("ref", &st.id);
                Action::request(Request::ComparePlayers(q.to_string()))
            }
            Message::Computed(req, c) => {
                if req == self.request {
                    self.busy = false;
                    self.computed = Some(c);
                }
                Action::none()
            }
            Message::OpenPlayer(id) => Action::task(self.panel.open(id, Scoring::Fm27)),
            Message::Panel(m) => self.panel.update(m).map(Message::Panel),
            Message::Go(r) => Action::request(Request::Navigate(r)),
        }
    }

    /// Try a scouted player in the squad (from another screen).
    pub fn try_player(&mut self, id: String, ctx: &Ctx) -> Task<Message> {
        self.ensure_loaded(ctx);
        self.trial_id = Some(id);
        self.compute(ctx)
    }

    pub fn datasets_changed(&mut self, ctx: &Ctx) -> Task<Message> {
        self.ensure_loaded(ctx);
        self.panel.datasets_changed(ctx);
        self.focus = None;
        self.compute(ctx)
    }

    /// The screen is shown: analyse again if the weight profiles changed meanwhile.
    pub fn shown(&mut self, ctx: &Ctx) -> Task<Message> {
        self.ensure_loaded(ctx);
        if self.computed_for != Some((ctx.data.generation, self.profiles.version)) { self.compute(ctx) } else { Task::none() }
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
                self.focus = None;
                self.changed(ctx)
            }
            Some(Change::ScrollMenu(y)) => Change::scroll_task(y),
            _ => Task::none(),
        }
    }

    /// The analysis as text, for comparing with the Electron app (test automation `dump`).
    pub fn describe(&self) -> String {
        let Some(c) = &self.computed else { return "no analysis".into() };
        let a = &c.analysis;
        let name = |id: &str| c.name(id).unwrap_or("?").to_string();
        let pick = |p: &Option<scoutreporter_core::squad::analysis::Pick>| p.as_ref().map_or("-".to_string(), |p| format!("{} {:.1}", name(&p.id), p.score));
        let mut out = format!(
            "first {:?} filled {} age {:?}; second {:?} filled {}\n",
            a.first_xi.average.map(|v| (v * 100.0).round() / 100.0),
            a.first_xi.filled,
            a.first_xi.average_age.map(|v| (v * 10.0).round() / 10.0),
            a.second_xi.average.map(|v| (v * 100.0).round() / 100.0),
            a.second_xi.filled
        );
        for (i, r) in a.slots.iter().enumerate() {
            out += &format!("{} | {} | {} | others {}\n", c.slots[i].spot.as_str(), pick(&r.starter), pick(&r.backup), r.others.len());
        }
        for f in &a.findings {
            out += &format!("finding {} {:?} at {:?}\n", f.kind.name(), f.severity, f.index.map(|i| c.slots[i].spot.as_str()));
        }
        for m in &a.rest {
            out += &format!("rest {} {:?} {:?} {:?}\n", name(&m.id), m.status, m.index.map(|i| c.slots[i].spot.as_str()), m.score.map(|v| (v * 10.0).round() / 10.0));
        }
        for u in c.upgrades.iter().flatten() {
            let names: Vec<String> = u.candidates.iter().map(|x| format!("{} {:.1}", name(&x.id), x.score)).collect();
            out += &format!("upgrade {} vs {}: {}\n", u.key, pick(&u.starter), names.join(", "));
        }
        if let Some((_, t)) = &c.trial {
            out += &format!("trial starts {:?} covers {:?} dropped {:?} first {:?} -> {:?}\n", t.starts_at, t.covers_at, t.dropped.iter().map(|d| name(d)).collect::<Vec<_>>(), t.first_average.before, t.first_average.after);
        }
        out
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        if squad(ctx).is_none() {
            return self.page(ctx, 0.0);
        }
        // The website's layout follows the window's width (Tailwind's lg and xl breakpoints).
        let screen = responsive(move |size| self.page(ctx, size.width));
        self.panel.view(ctx, screen, Message::Panel)
    }

    /// The page for a window `width` px wide.
    fn page<'a>(&'a self, ctx: &'a Ctx, width: f32) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let header = page_header(tr.t("squad.title"), Some(widgets::para_muted(tr.t("squad.intro"), dir).size(theme::TEXT).into()), None, dir);
        let mut col = column![header].spacing(20).width(Length::Fill);
        let Some(sq) = squad(ctx) else {
            let empty = rich::muted(tr.parts("squad.noImport.desktop", &[]), vec![], ctx.colors(), theme::SM, dir);
            col = col.push(panel(container(empty).center_x(Length::Fill)).padding([40, 24]));
            return page(col, 1280.0);
        };
        let main = container(self.main(ctx, width >= ui::XL)).width(Length::Fill);
        col = if width >= ui::LG {
            let setup = container(self.setup(ctx, &sq)).width(Length::Fixed(ui::SETUP_W));
            col.push(dir.row([setup.into(), main.into()]).spacing(20).align_y(Alignment::Start))
        } else {
            col.push(column![self.setup(ctx, &sq), main].spacing(20))
        };
        page(col, 1280.0)
    }

    fn setup<'a>(&'a self, ctx: &'a Ctx, sq: &PlayersData) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let reset: Element<'a, Message> = ui::icon_button(Icon::RotateCcw, tr.t("squad.setup.reset"), Kind::Ghost, Size::Sm, dir).on_press(Message::Reset).into();
        let mut body = column![basis::toggle(ctx, self.basis(ctx), Message::Basis, Self::has_potential(ctx), "Squad Hidden Attributes")].spacing(14).padding([14, 16]);
        // A scan has no squad status column: loans can be counted when the scan lists any.
        let loans = sq.source.loaned_out.as_ref().map_or(0, Vec::len);
        if loans > 0 {
            body = body.push(column![
                ui::muted_line(tr.t("squad.setup.availability"), theme::SMALL, dir),
                ui::check(self.settings.include_loans, tr.t("squad.setup.includeLoans"), tr.f("squad.setup.loanHint", &[("count", num(loans as f64))]), Message::IncludeLoans, dir),
            ]
            .spacing(6));
        }
        let editor = container(self.editor.view(ctx, &self.settings.slots, &self.profiles.list, Message::Editor, 288.0)).padding([14, 16]);
        panel(column![ui::panel_head(tr.t("squad.setup.title"), vec![], Some(reset), dir), body, hr(), editor]).into()
    }

    fn main<'a>(&'a self, ctx: &'a Ctx, wide: bool) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let mut col = column![].spacing(16).width(Length::Fill);
        let Some(c) = self.computed.as_ref() else {
            return col.push(ui::muted_line(tr.t("common.loading"), theme::SMALL, dir)).into();
        };
        if self.busy {
            col = col.push(ui::muted_line(tr.t("desktop.growth.updating"), theme::SMALL, dir));
        }
        let a = &c.analysis;
        if a.first_xi.filled < c.slots.len() {
            let mut positions: Vec<String> = Vec::new();
            for (i, r) in a.slots.iter().enumerate() {
                let p = ltr(slot_label(c.slots[i].slot), dir);
                if r.starter.is_none() && !positions.contains(&p) {
                    positions.push(p);
                }
            }
            col = col.push(notice::notice(tr.t("squad.cannotFill.title"), tr.f("squad.cannotFill.body", &[("positions", crate::i18n::s(positions.join(", ")))]), dir));
        }
        match (&self.trial_id, &c.trial) {
            (Some(_), Some((ti, t))) => col = col.push(trial::view(ctx, c, &c.scouting.players[*ti], t)),
            (Some(_), None) => col = col.push(notice::notice(tr.t("squad.trialMissing.title"), tr.t("squad.trialMissing.body"), dir)),
            _ => {}
        }
        let focus = self.focus.filter(|f| *f < c.slots.len());
        col = col.push(overview::view(ctx, c, self.shown, focus, wide));
        col = col.push(depth::view(ctx, c));
        let show_potential = Self::has_potential(ctx) && !c.potential_basis;
        if let Some(r) = rest::view(ctx, c, &self.open, show_potential) {
            col = col.push(r);
        }
        col = col.push(upgrades::view(ctx, c, self.trial_id.as_deref()));
        col.push(container(ui::muted_line(tr.t("squad.footnote"), theme::SMALL, dir)).max_width(768)).into()
    }
}

