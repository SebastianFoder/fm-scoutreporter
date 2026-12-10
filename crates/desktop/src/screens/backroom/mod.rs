//! Best backroom (port of BackroomClient.tsx): the strongest set of staff for the roles you want,
//! nobody hired twice (`core::staff::backroom::pick_backroom`). Presets, counts per role, free
//! agents and preferred-job filters, locks and exclusions, kept under the web app's key
//! `bestBackroomSettings` with the same JSON. The pick runs on a worker thread.

use std::fmt;
use std::sync::Arc;
use std::time::Instant;

use iced::widget::{button as iced_button, column, container, pick_list, text};
use iced::{Alignment, Border, Element, Length, Task, Theme};
use scoutreporter_core::staff::backroom::{
    BackroomCounts, BackroomLock, BackroomOptions, BackroomResult, MAX_PER_ROLE, ShortRole, backroom_presets, clean_counts, clean_counts_typed, clean_locks, clean_locks_typed,
    matching_preset, pick_backroom,
};
use scoutreporter_core::staff::staff_parser::StaffMember;
use scoutreporter_core::staff::staff_roles::{STAFF_ROLE_GROUPS, STAFF_ROLES, StaffRole, StaffRoleScore, roles_for_job, staff_role_index};
use serde::Serialize;
use serde_json::Value;

use crate::ctx::Ctx;
use crate::datasets::StaffData;
use crate::fonts;
use crate::i18n::{num, s};
use crate::icons::{self, Icon};
use crate::screens::staff::cells::{self, StaffIcon, tip};
use crate::screens::staff::detail::{self, RankBy};
use crate::screens::staff::text::{self as copy, ValueMode};
use crate::screens::{Action, Request, Route};
use crate::store::keys;
use crate::theme::{self, alpha, colors};
use crate::widgets::grade::{self, StampSize};
use crate::widgets::{self, hr, notice, overlay, page, page_header, panel, rich};
use crate::work;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    counts: BackroomCounts,
    free_agents_only: bool,
    preferred_job_only: bool,
    excluded: Vec<String>,
    /// Staff kept in their slot (signed, or still negotiating) while the rest is re-picked.
    locked: Vec<BackroomLock>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { counts: backroom_presets()[0].counts.clone(), free_agents_only: false, preferred_job_only: false, excluded: Vec::new(), locked: Vec::new() }
    }
}

/// JavaScript truthiness of a JSON value.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

impl Settings {
    /// The stored settings, cleaned as BackroomClient's loadSettings does.
    pub fn from_json(raw: Option<&str>) -> Settings {
        let Some(Value::Object(s)) = raw.and_then(|r| serde_json::from_str::<Value>(r).ok()) else { return Settings::default() };
        let counts = match s.get("counts") {
            Some(c) if truthy(c) => clean_counts(c),
            _ => Settings::default().counts,
        };
        let excluded = s.get("excluded").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
        let locked = clean_locks(s.get("locked").unwrap_or(&Value::Null), &counts);
        Settings {
            free_agents_only: s.get("freeAgentsOnly") == Some(&Value::Bool(true)),
            preferred_job_only: s.get("preferredJobOnly") == Some(&Value::Bool(true)),
            counts,
            excluded,
            locked,
        }
    }

    /// New counts drop locks the roles no longer have room for.
    fn set_counts(&mut self, counts: &BackroomCounts) {
        self.counts = clean_counts_typed(counts);
        self.locked = clean_locks_typed(&self.locked, &self.counts);
    }

    fn filtered(&self) -> bool {
        self.free_agents_only || self.preferred_job_only || !self.excluded.is_empty()
    }
}

/// A pick, by index into the staff.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub role: &'static StaffRole,
    pub index: usize,
    pub score: f64,
    pub coverage: f64,
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Empty,
    Short(Vec<ShortRole>),
    Ok { picks: Vec<Pick>, total_score: f64 },
}

/// Position of `m` in `staff` (it is one of its elements).
fn index_in(staff: &[StaffMember], m: &StaffMember) -> usize {
    (std::ptr::from_ref(m) as usize - staff.as_ptr() as usize) / std::mem::size_of::<StaffMember>()
}

/// The backroom for these settings (blocking).
pub fn compute(data: &StaffData, settings: &Settings) -> Outcome {
    let opts = BackroomOptions {
        free_agents_only: settings.free_agents_only,
        preferred_job_only: settings.preferred_job_only,
        excluded: settings.excluded.clone(),
        locked: settings.locked.clone(),
    };
    let staff = &data.staff;
    match pick_backroom(staff, &settings.counts, &opts) {
        BackroomResult::Empty => Outcome::Empty,
        BackroomResult::Short { roles } => Outcome::Short(roles),
        BackroomResult::Ok { picks, total_score } => Outcome::Ok {
            picks: picks.iter().map(|p| Pick { role: p.role, index: index_in(staff, p.member), score: p.score, coverage: p.coverage, locked: p.locked }).collect(),
            total_score,
        },
    }
}

fn on_job(member: &StaffMember, role: &StaffRole) -> bool {
    roles_for_job(&member.preferred_job).iter().any(|r| r.id == role.id)
}

/// An entry of the preset list (None: custom counts).
#[derive(Clone, Debug, PartialEq)]
pub struct PresetChoice(Option<&'static str>, String);

impl fmt::Display for PresetChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.1)
    }
}

#[derive(Default)]
pub struct State {
    settings: Settings,
    /// The settings were read from the store.
    loaded: bool,
    outcome: Option<Arc<Outcome>>,
    /// Bumped per pick; an older answer is dropped.
    request: u64,
    asked_at: Option<Instant>,
    /// The member in the detail panel and the role they were picked for.
    opened: Option<(usize, usize)>,
    generation: u64,
}

#[derive(Clone, Debug)]
pub enum Message {
    Preset(PresetChoice),
    Count(usize, u32),
    Reset,
    FreeOnly(bool),
    PreferredOnly(bool),
    ToggleLock(usize, String),
    Exclude(String),
    Allow(String),
    ClearExcluded,
    UnlockAll,
    Open(usize, usize),
    Close,
    Picked(u64, Arc<Outcome>),
    Go(Route),
}

impl State {
    fn ensure_loaded(&mut self, ctx: &Ctx) {
        if !self.loaded {
            self.settings = Settings::from_json(ctx.store.get(keys::BEST_BACKROOM_SETTINGS));
            self.loaded = true;
        }
    }

    pub fn datasets_changed(&mut self, ctx: &Ctx) -> Task<Message> {
        self.ensure_loaded(ctx);
        self.generation = ctx.data.generation;
        self.opened = None;
        self.outcome = None;
        self.pick(ctx)
    }

    /// Pick again on a worker thread.
    fn pick(&mut self, ctx: &Ctx) -> Task<Message> {
        self.request += 1;
        let data = ctx.data.staff.clone();
        if data.is_empty() {
            self.outcome = None;
            return Task::none();
        }
        let (req, settings) = (self.request, self.settings.clone());
        self.asked_at = Some(Instant::now());
        work::blocking(move || {
            let started = Instant::now();
            let out = compute(&data, &settings);
            crate::screens::staff::timing!(started, "backroom picked from {} staff", data.len());
            Message::Picked(req, Arc::new(out))
        })
    }

    /// Store the settings and pick again.
    fn changed(&mut self, ctx: &mut Ctx) -> Action<Message> {
        if let Ok(json) = serde_json::to_string(&self.settings) {
            ctx.store.set(keys::BEST_BACKROOM_SETTINGS, json);
        }
        Action::task(self.pick(ctx))
    }

    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        self.ensure_loaded(ctx);
        if self.generation != ctx.data.generation {
            return Action::task(self.datasets_changed(ctx));
        }
        match msg {
            Message::Preset(PresetChoice(Some(id), _)) => {
                let Some(p) = backroom_presets().iter().find(|p| p.id == id) else { return Action::none() };
                self.settings.set_counts(&p.counts);
                self.changed(ctx)
            }
            Message::Preset(PresetChoice(None, _)) => Action::none(),
            Message::Count(role, n) => {
                let mut counts = self.settings.counts.clone();
                counts.insert(STAFF_ROLES[role].id.to_string(), n.min(MAX_PER_ROLE));
                self.settings.set_counts(&counts);
                self.changed(ctx)
            }
            Message::Reset => {
                self.settings = Settings::default();
                self.changed(ctx)
            }
            Message::FreeOnly(on) => {
                self.settings.free_agents_only = on;
                self.changed(ctx)
            }
            Message::PreferredOnly(on) => {
                self.settings.preferred_job_only = on;
                self.changed(ctx)
            }
            Message::ToggleLock(role, id) => {
                let locked = &mut self.settings.locked;
                if locked.iter().any(|l| l.id == id) {
                    locked.retain(|l| l.id != id);
                } else {
                    locked.push(BackroomLock { role: STAFF_ROLES[role].id.to_string(), id });
                }
                self.changed(ctx)
            }
            // Contract talks failed, or they're just not wanted: drop any lock and leave them out.
            Message::Exclude(id) => {
                self.settings.locked.retain(|l| l.id != id);
                self.settings.excluded.push(id);
                self.changed(ctx)
            }
            Message::Allow(id) => {
                self.settings.excluded.retain(|x| *x != id);
                self.changed(ctx)
            }
            Message::ClearExcluded => {
                self.settings.excluded.clear();
                self.changed(ctx)
            }
            Message::UnlockAll => {
                self.settings.locked.clear();
                self.changed(ctx)
            }
            Message::Open(i, role) => {
                self.opened = Some((i, role));
                Action::none()
            }
            Message::Close => {
                self.opened = None;
                Action::none()
            }
            Message::Picked(req, outcome) => {
                if req == self.request {
                    if let Some(at) = self.asked_at.take() {
                        crate::screens::staff::timing!(at, "backroom shown");
                    }
                    self.outcome = Some(outcome);
                }
                Action::none()
            }
            Message::Go(r) => Action::request(Request::Navigate(r)),
        }
    }

    pub fn key(&mut self, key: &iced::keyboard::Key) -> Task<Message> {
        if let iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape) = key {
            self.opened = None;
        }
        Task::none()
    }

    /// A test command (feature `automation`): `preset <id>`, `count <role id> <n>`, `reset`,
    /// `free 0|1`, `pref 0|1`, `lock <pick>`, `exclude <pick>`, `clear`, `unlock`, `open <pick>`,
    /// `close` (picks numbered from 0 in the table's order).
    pub fn automation(&self, cmd: &str, ctx: &Ctx) -> Option<Message> {
        let (verb, arg) = cmd.split_once(' ').unwrap_or((cmd, ""));
        let pick = |a: &str| -> Option<Pick> {
            let Some(Outcome::Ok { picks, .. }) = self.outcome.as_deref() else { return None };
            picks.get(a.parse::<usize>().ok()?).copied()
        };
        let id_of = |i: usize| ctx.data.staff.staff[i].unique_id.clone();
        Some(match verb {
            "preset" => Message::Preset(PresetChoice(backroom_presets().iter().find(|p| p.id == arg).map(|p| p.id), String::new())),
            "count" => {
                let (id, n) = arg.split_once(' ')?;
                Message::Count(STAFF_ROLES.iter().position(|r| r.id == id)?, n.parse().ok()?)
            }
            "reset" => Message::Reset,
            "free" => Message::FreeOnly(arg == "1"),
            "pref" => Message::PreferredOnly(arg == "1"),
            "lock" => pick(arg).map(|p| Message::ToggleLock(staff_role_index(p.role), id_of(p.index)))?,
            "exclude" => pick(arg).map(|p| Message::Exclude(id_of(p.index)))?,
            "clear" => Message::ClearExcluded,
            "unlock" => Message::UnlockAll,
            "open" => pick(arg).map(|p| Message::Open(p.index, staff_role_index(p.role)))?,
            "close" => Message::Close,
            _ => return None,
        })
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let data = &ctx.data.staff;
        let back = cells::icon_button(StaffIcon::ArrowLeft, tr.t("staff.backroom.staffList"), theme::button_outline, false, false, dir).on_press(Message::Go(Route::Staff));
        let intro = widgets::para_muted(tr.t("staff.backroom.intro"), dir).size(theme::TEXT).into();
        let mut col = column![page_header(tr.t("staff.backroom.title"), Some(intro), Some(back.into()), dir)].spacing(20).width(Length::Fill);
        if data.is_empty() {
            col = col.push(crate::screens::placeholder::no_import(ctx, "staff.noImport.desktop"));
            return page(col, 1280.0);
        }

        let mut results = column![].spacing(16).width(Length::Fill);
        match self.outcome.as_deref() {
            Some(Outcome::Empty) => results = results.push(notice::notice(tr.t("staff.backroom.empty.title"), tr.t("staff.backroom.empty.body"), dir)),
            Some(Outcome::Short(roles)) => {
                let mut lines: Vec<String> = roles
                    .iter()
                    .map(|r| tr.f("staff.backroom.short.role", &[("role", s(copy::role_name(tr, r.role))), ("wanted", num(r.wanted)), ("eligible", num(r.eligible as f64))]))
                    .collect();
                lines.push(tr.f("staff.backroom.short.explain", &[("filtered", s(if self.settings.filtered() { "yes" } else { "no" }))]));
                results = results.push(notice::notice(tr.t("staff.backroom.short.title"), lines.join(" "), dir));
            }
            Some(Outcome::Ok { picks, total_score }) => results = results.push(self.result_panel(ctx, data, picks, *total_score)),
            None => {}
        }
        if !self.settings.excluded.is_empty() {
            results = results.push(self.excluded_view(ctx, data));
        }
        results = results.push(rich::muted(tr.parts("staff.backroom.footer", &[]), vec![("link", Message::Go(Route::Staff))], ctx.colors(), theme::SMALL, dir));

        let body = dir.row([container(self.setup(ctx)).width(320).into(), results.into()]).spacing(20).align_y(Alignment::Start);
        let screen = page(col.push(body), 1280.0);
        match self.opened.filter(|(i, _)| *i < data.len()) {
            Some((i, role)) => {
                let panel = detail::view(ctx, i, RankBy::Role(role), ValueMode::Words, Message::Close);
                overlay::side_panel(screen, panel, Message::Close, detail::WIDTH, dir)
            }
            None => screen,
        }
    }

    /// Roles and counts, preset, filters.
    fn setup<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let reset = cells::icon_button(StaffIcon::RotateCcw, tr.t("staff.backroom.reset"), theme::button_ghost, true, false, dir).on_press(Message::Reset);
        let head = dir.row([widgets::section_title(tr.t("fm.terms.roles")).width(Length::Fill).align_x(dir.text_start()).into(), reset.into()]).align_y(Alignment::Center);

        let label = |key: &str| -> String {
            let k = format!("fm.backroomSets.{key}");
            if tr.has(&k) { tr.t(&k) } else { backroom_presets().iter().find(|p| p.id == key).map_or_else(String::new, |p| p.name.to_string()) }
        };
        let mut presets: Vec<PresetChoice> = backroom_presets().iter().map(|p| PresetChoice(Some(p.id), label(p.id))).collect();
        let custom = PresetChoice(None, tr.t("staff.backroom.custom"));
        let current = matching_preset(&self.settings.counts).map(|p| p.id);
        let selected = presets.iter().find(|c| c.0 == current && current.is_some()).cloned().unwrap_or_else(|| custom.clone());
        presets.push(custom);
        let preset = column![
            widgets::small(tr.t("staff.backroom.preset")),
            pick_list(presets, Some(selected), Message::Preset).text_size(theme::SM).padding([7, 10]).width(Length::Fill).style(theme::select).menu_style(theme::menu),
        ]
        .spacing(4)
        .align_x(dir.start());

        let mut body = column![preset].spacing(14).padding([14, 16]);
        for g in STAFF_ROLE_GROUPS {
            let mut list = column![widgets::small(copy::role_group(tr, g)).font(fonts::SEMIBOLD).style(theme::ink).width(Length::Fill).align_x(dir.text_start())].spacing(0);
            let roles: Vec<(usize, &StaffRole)> = STAFF_ROLES.iter().enumerate().filter(|(_, r)| r.group == g).collect();
            for (k, &(i, r)) in roles.iter().enumerate() {
                let n = self.settings.counts.get(r.id).copied().unwrap_or(0);
                let name = widgets::sm(copy::role_short_name(tr, r)).wrapping(text::Wrapping::None);
                let name = if n > 0 { name } else { name.style(theme::muted) };
                let name = container(tip(name, copy::role_summary(tr, r))).width(Length::Fill).align_x(dir.start()).clip(true);
                // `disabled:opacity-40` at 0 and at the most per role.
                let step = |icon: StaffIcon, msg: Option<Message>| -> Element<'a, Message> {
                    let svg = if msg.is_some() { icons::muted } else { faint_icon };
                    cells::icon_only(icon, 28.0, 14.0, svg, stepper, dir).on_press_maybe(msg).into()
                };
                let count = text(tr.int(n)).size(theme::SM).font(if n > 0 { fonts::SEMIBOLD } else { fonts::REGULAR }).width(20).align_x(iced::alignment::Horizontal::Center);
                let count = if n > 0 { count } else { count.style(theme::muted) };
                let stepper_row = dir.row([step(StaffIcon::Minus, (n > 0).then(|| Message::Count(i, n - 1))), count.into(), step(StaffIcon::Plus, (n < MAX_PER_ROLE).then(|| Message::Count(i, n + 1)))]).spacing(4).align_y(Alignment::Center);
                list = list.push(container(dir.row([name.into(), stepper_row.into()]).spacing(8).align_y(Alignment::Center)).padding([4, 0]));
                if k + 1 < roles.len() {
                    list = list.push(hr());
                }
            }
            body = body.push(list);
        }
        let check = |on: bool, f: fn(bool) -> Message| iced::widget::checkbox(on).size(16).style(theme::check).on_toggle(f);
        let free = dir.row([check(self.settings.free_agents_only, Message::FreeOnly).into(), widgets::sm(tr.t("staff.list.freeAgentsOnly")).into()]).spacing(8).align_y(Alignment::Center);
        let pref_text = column![widgets::para(tr.t("staff.backroom.preferredJobOnly"), dir), widgets::para_muted(tr.t("staff.backroom.preferredJobOnlyHint"), dir).size(theme::TINY)].spacing(2).width(Length::Fill);
        let pref = dir.row([container(check(self.settings.preferred_job_only, Message::PreferredOnly)).padding(iced::Padding { top: 2.0, ..Default::default() }).into(), pref_text.into()]).spacing(8).align_y(Alignment::Start);
        body = body.push(column![hr(), column![free, pref].spacing(8).padding(iced::Padding { top: 12.0, ..Default::default() })]);
        panel(column![container(head).padding([12, 16]), hr(), body]).into()
    }

    fn result_panel<'a>(&'a self, ctx: &'a Ctx, data: &'a StaffData, picks: &'a [Pick], total_score: f64) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;

        let wanted: u32 = self.settings.counts.values().sum();
        let locked = picks.iter().filter(|p| p.locked).count();
        let off_job = picks.iter().filter(|p| !on_job(&data.staff[p.index], p.role)).count();
        let average = if picks.is_empty() { 0.0 } else { total_score / picks.len() as f64 };

        let mut summary: Vec<Element<'a, Message>> = vec![
            widgets::sm(tr.f("staff.backroom.result.summary", &[("count", num(wanted))])).style(theme::muted).into(),
            widgets::strong(tr.fixed(average, 2)).into(),
            tip(
                grade::stamp::<Message>(average, StampSize::Sm),
                tr.f(
                    "common.grade.titleWithLabel",
                    &[("label", s(tr.t("staff.backroom.result.averageLabel"))), ("grade", s(scoutreporter_core::grades::grade_for(average).grade)), ("score", s(tr.fixed(average, 1)))],
                ),
            ),
        ];
        if off_job > 0 {
            summary.push(widgets::sm(tr.f("staff.backroom.result.offJob", &[("count", num(off_job as f64))])).style(theme::muted).into());
        }
        if locked > 0 {
            summary.push(widgets::sm(tr.f("staff.backroom.result.locked", &[("count", num(locked as f64))])).style(theme::muted).into());
            summary.push(widgets::button::link(tr.t("staff.backroom.result.unlockAll")).on_press(Message::UnlockAll).into());
        }
        let head = column![
            widgets::section_title(tr.t("staff.backroom.result.title")).width(Length::Fill).align_x(dir.text_start()),
            dir.row(summary).spacing(6).align_y(Alignment::Center).wrap().vertical_spacing(4).align_x(dir.start()),
        ]
        .spacing(4);

        // Role, staff, preferred job, score, lock and remove.
        let widths = [Length::Fixed(190.0), Length::Fill, Length::Fixed(170.0), Length::Fixed(120.0), Length::Fixed(76.0)];
        let line = |cells: [Element<'a, Message>; 5], height: f32| -> Element<'a, Message> {
            let aligns = [dir.start(), dir.start(), dir.start(), dir.end(), dir.end()];
            let cells = cells.into_iter().zip(widths).zip(aligns).map(|((e, w), a)| container(e).width(w).align_x(a).center_y(Length::Fixed(height)).padding([0, 10]).clip(true).into());
            dir.row(cells).into()
        };
        let header_cell = |s: String| -> Element<'a, Message> { text(s).size(theme::TINY).font(fonts::SEMIBOLD).style(theme::muted).into() };
        let header = line(
            [
                header_cell(tr.t("fm.terms.role")),
                header_cell(tr.t("fm.terms.staff")),
                header_cell(tr.t("staff.preferredJob")),
                tip(header_cell(tr.t("staff.backroom.result.score")), tr.t("staff.backroom.result.scoreTitle")),
                iced::widget::space().into(),
            ],
            32.0,
        );
        let mut table = column![container(header).style(theme::table_header), hr()];
        for g in STAFF_ROLE_GROUPS {
            let rows: Vec<&Pick> = picks.iter().filter(|p| p.role.group == g).collect();
            if rows.is_empty() {
                continue;
            }
            let group = widgets::small(copy::role_group(tr, g)).font(fonts::SEMIBOLD).style(theme::ink);
            table = table.push(container(group).padding([6, 10]).width(Length::Fill).align_x(dir.start()).style(theme::table_header)).push(hr());
            for (k, &&p) in rows.iter().enumerate() {
                let first_of_role = k == 0 || rows[k - 1].role.id != p.role.id;
                let m = &data.staff[p.index];
                let role_i = staff_role_index(p.role);
                // The summary on the whole cell, also under the first row of a role (the website's `td` title).
                let role_text: Element<'a, Message> = if first_of_role { widgets::small(copy::role_name(tr, p.role)).style(theme::ink).into() } else { iced::widget::space().into() };
                let role = tip(container(role_text).width(Length::Fill).center_y(Length::Fixed(48.0)).align_x(dir.start()), copy::role_summary(tr, p.role));
                let mut sub = if m.club.is_empty() { tr.t("staff.freeAgent") } else { m.club.clone() };
                if !m.personality.is_empty() {
                    sub = format!("{sub} \u{b7} {}", m.personality);
                }
                let name = iced_button(widgets::strong(m.name.clone())).padding(0).style(name_link).on_press(Message::Open(p.index, role_i));
                let who = column![name, widgets::small(sub).size(theme::TINY)].spacing(1).align_x(dir.start());
                let job_text = if m.preferred_job.is_empty() { "\u{2013}".to_string() } else { m.preferred_job.clone() };
                let job: Element<'a, Message> = if on_job(m, p.role) {
                    widgets::small(job_text).wrapping(text::Wrapping::None).style(theme::ink).into()
                } else {
                    tip(widgets::small(job_text).wrapping(text::Wrapping::None), tr.t("staff.backroom.result.offJobTitle"))
                };
                let score = StaffRoleScore { role: p.role, score: p.score, coverage: p.coverage };
                let lock_tip = tr.t(if p.locked { "staff.backroom.result.lockedTitle" } else { "staff.backroom.result.lockTitle" });
                let lock = cells::icon_only(
                    if p.locked { StaffIcon::Lock } else { StaffIcon::LockOpen },
                    32.0,
                    16.0,
                    if p.locked { icons::accent } else { icons::muted },
                    if p.locked { theme::button_outline } else { theme::button_icon },
                    dir,
                )
                .on_press(Message::ToggleLock(role_i, m.unique_id.clone()));
                let remove = widgets::button::icon(Icon::X, widgets::button::Kind::Icon, widgets::button::Size::Sm).on_press(Message::Exclude(m.unique_id.clone()));
                let actions = dir.row([tip(lock, lock_tip), tip(remove, tr.t("staff.backroom.result.excludeTitle"))]).spacing(2).align_y(Alignment::Center);
                let row = line([role, who.into(), job, cells::score_with_tip(tr, Some(&score), StampSize::Sm, dir), actions.into()], 48.0);
                let row = container(row).width(Length::Fill).style(move |t: &Theme| container::Style {
                    background: p.locked.then(|| alpha(colors(t).accent, 0.05).into()),
                    ..Default::default()
                });
                table = table.push(row).push(hr());
            }
        }
        panel(column![container(head).padding([12, 16]), hr(), table]).into()
    }

    fn excluded_view<'a>(&'a self, ctx: &'a Ctx, data: &'a StaffData) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let ids: std::collections::HashSet<&str> = self.settings.excluded.iter().map(String::as_str).collect();
        let mut items: Vec<Element<'a, Message>> = vec![widgets::sm(tr.t("staff.backroom.excluded")).style(theme::muted).into()];
        for m in data.staff.iter().filter(|s| ids.contains(s.unique_id.as_str())) {
            let chip = dir.row([widgets::small(m.name.clone()).style(theme::ink).into(), icons::icon(Icon::X, 14.0).style(icons::muted).into()]).spacing(4).align_y(Alignment::Center);
            let b = iced_button(container(chip).center_y(Length::Fill)).height(28).padding([0, 8]).style(theme::button_outline).on_press(Message::Allow(m.unique_id.clone()));
            items.push(tip(b, tr.t("staff.backroom.allowAgainTitle")));
        }
        items.push(widgets::button::link(tr.t("staff.backroom.clearAll")).on_press(Message::ClearExcluded).into());
        dir.row(items).spacing(6).align_y(Alignment::Center).wrap().vertical_spacing(6).align_x(dir.start()).into()
    }
}

/// A name that opens the detail panel: semibold ink, accent when hovered.
fn name_link(t: &Theme, status: iced_button::Status) -> iced_button::Style {
    let c = colors(t);
    let hover = matches!(status, iced_button::Status::Hovered | iced_button::Status::Pressed);
    iced_button::Style { background: None, text_color: if hover { c.accent } else { c.ink }, ..Default::default() }
}

/// The steppers' square outline buttons (`border border-line hover:bg-paper`), at 40% when
/// disabled.
fn stepper(t: &Theme, status: iced_button::Status) -> iced_button::Style {
    let c = colors(t);
    let (background, border) = match status {
        iced_button::Status::Hovered | iced_button::Status::Pressed => (Some(c.paper.into()), c.line),
        iced_button::Status::Disabled => (None, alpha(c.line, 0.4)),
        iced_button::Status::Active => (None, c.line),
    };
    iced_button::Style { background, text_color: c.muted, border: Border { color: border, width: 1.0, radius: theme::RADIUS.into() }, ..Default::default() }
}

/// A disabled stepper's icon.
fn faint_icon(t: &Theme, _: iced::widget::svg::Status) -> iced::widget::svg::Style {
    iced::widget::svg::Style { color: Some(alpha(colors(t).muted, 0.4)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scoutreporter_core::staff::staff_parser::parse_staff_csv;
    use scoutreporter_core::storage::ImportSource;

    #[test]
    fn settings_round_trip_in_the_web_format() {
        let s = Settings { free_agents_only: true, excluded: vec!["1".into()], locked: vec![BackroomLock { role: "scout".into(), id: "2".into() }], ..Settings::default() };
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.starts_with(r#"{"counts":{"assistant-manager":1,"#), "{json}");
        assert!(json.ends_with(r#""freeAgentsOnly":true,"preferredJobOnly":false,"excluded":["1"],"locked":[{"role":"scout","id":"2"}]}"#));
        assert_eq!(Settings::from_json(Some(&json)), s);
    }

    #[test]
    fn stored_settings_are_cleaned() {
        assert_eq!(Settings::from_json(None), Settings::default());
        assert_eq!(Settings::from_json(Some("not json")), Settings::default());
        assert_eq!(Settings::from_json(Some("null")), Settings::default());
        let s = Settings::from_json(Some(r#"{"counts":{"scout":2,"nope":1,"physio":40},"freeAgentsOnly":1,"excluded":["a",3],"locked":[{"role":"scout","id":"x"},{"role":"manager","id":"y"}]}"#));
        assert_eq!(s.counts.get("scout"), Some(&2));
        assert_eq!(s.counts.get("physio"), Some(&MAX_PER_ROLE));
        assert!(!s.counts.contains_key("nope"));
        assert!(!s.free_agents_only);
        assert_eq!(s.excluded, vec!["a".to_string()]);
        assert_eq!(s.locked, vec![BackroomLock { role: "scout".into(), id: "x".into() }]);
        assert_eq!(Settings::from_json(Some("{}")).counts, Settings::default().counts);
    }

    #[test]
    fn picks_the_full_backroom_with_locks() {
        let csv = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../packages/core/fixtures/staff.csv"));
        let r = parse_staff_csv(csv);
        let d = StaffData::new(r.staff, r.columns, ImportSource::default());
        let s = Settings::default();
        let Outcome::Ok { picks, total_score } = compute(&d, &s) else { panic!("expected a backroom") };
        assert_eq!(picks.len() as u32, s.counts.values().sum::<u32>());
        assert!(total_score > 0.0);
        let ids: std::collections::HashSet<usize> = picks.iter().map(|p| p.index).collect();
        assert_eq!(ids.len(), picks.len(), "nobody hired twice");
        let first = picks.iter().find(|p| p.role.id == "scout").unwrap();
        let mut locked = s.clone();
        locked.locked = vec![BackroomLock { role: "scout".into(), id: d.staff[first.index].unique_id.clone() }];
        let Outcome::Ok { picks, .. } = compute(&d, &locked) else { panic!() };
        assert!(picks.iter().any(|p| p.locked && p.index == first.index));
        let mut empty = s.clone();
        empty.counts.clear();
        assert_eq!(compute(&d, &empty), Outcome::Empty);
    }
}
