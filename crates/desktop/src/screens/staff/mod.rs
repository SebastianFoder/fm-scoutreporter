//! Staff (port of StaffClient.tsx): every staff member of the scan scored on the 17 staff roles,
//! ranked by their best role, their preferred job or one role; filters for job, free agents, your
//! own club and a search; ratings as words or numbers; paging or all rows in the virtualised
//! table; the detail panel.
//!
//! 40,000 staff stay quick because the work is split by what it depends on: best roles come with
//! the load (`StaffData::best`), the order is computed once per sort (indices), filters only walk
//! that order, and the table builds only the rows in view.

pub mod cells;
pub mod detail;
pub mod pager;
pub mod text;

use std::fmt;
use std::time::Instant;

use iced::widget::{Id, column, container, pick_list, rich_text, span, text_input};
use iced::{Alignment, Element, Font, Length, Task};
use scoutreporter_core::staff::staff_attributes::{STAFF_ATTRIBUTE_GROUPS, STAFF_ATTRIBUTES, STAFF_RATING_BANDS, StaffAttributeKey, StaffRating};
use scoutreporter_core::staff::staff_parser::is_free_agent;
use scoutreporter_core::staff::staff_roles::{STAFF_ROLES, StaffRole, StaffRoleScore, roles_for_job, weighted_attributes};
use scoutreporter_core::text::compare_names;
use scoutreporter_core::util::js_cmp;
use scoutreporter_i18n::Part;

use self::cells::StaffIcon;
use self::detail::RankBy;
use self::pager::Pager;
use self::text::{self as copy, ValueMode};
use crate::ctx::Ctx;
use crate::datasets::StaffData;
use crate::fonts;
use crate::i18n::{num, s};
use crate::screens::{Action, Request, Route};
use crate::store::keys;
use crate::theme::{self, Colors};
use crate::widgets::grade::StampSize;
use crate::widgets::table::{self, Column, Nav, SortDir, TableEvent, TableMsg, TableState, Width};
use crate::widgets::{self, overlay, page_header, panel, rich, segmented};

/// Prints how long a step took (test builds only).
macro_rules! timing {
    ($started:expr, $($arg:tt)*) => {
        #[cfg(feature = "automation")]
        eprintln!("[staff] {} in {:.1} ms", format!($($arg)*), $started.elapsed().as_secs_f64() * 1000.0);
        #[cfg(not(feature = "automation"))]
        let _ = $started;
    };
}
pub(crate) use timing;

const ROW_HEIGHT: f32 = 44.0;
const FM_SCORING: &str = "https://github.com/jamiebolden/fm-scoring/blob/main/weights/fm27_staff.md";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SortKey {
    Name,
    Score,
    Best,
    Attr(StaffAttributeKey),
}

pub struct State {
    rank_by: RankBy,
    job: Option<String>,
    free_only: bool,
    show_all_attrs: bool,
    query: String,
    search_id: Id,
    mode: ValueMode,
    sort: SortKey,
    asc: bool,
    pager: Pager,
    table: TableState,
    /// Every member's index, in the table's order (rebuilt per sort).
    sorted: Vec<u32>,
    /// `sorted` through the filters.
    filtered: Vec<u32>,
    /// FM preferred jobs and how many have each, by name.
    jobs: Vec<(String, usize)>,
    /// Staff at your club.
    mine: usize,
    /// The member in the detail panel.
    open: Option<usize>,
    /// "How staff are scored" is shown.
    method: bool,
    generation: u64,
}

impl Default for State {
    fn default() -> Self {
        State {
            rank_by: RankBy::Best,
            job: None,
            free_only: false,
            show_all_attrs: false,
            query: String::new(),
            search_id: Id::unique(),
            mode: ValueMode::Words,
            sort: SortKey::Score,
            asc: false,
            pager: Pager::default(),
            table: TableState::new(ROW_HEIGHT),
            sorted: Vec::new(),
            filtered: Vec::new(),
            jobs: Vec::new(),
            mine: 0,
            open: None,
            method: false,
            generation: u64::MAX,
        }
    }
}

/// An entry of the "Rank by" list.
#[derive(Clone, Debug, PartialEq)]
pub struct RankChoice(RankBy, String);

impl fmt::Display for RankChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.1)
    }
}

/// An entry of the job list (None: all jobs).
#[derive(Clone, Debug, PartialEq)]
pub struct JobChoice(Option<String>, String);

impl fmt::Display for JobChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.1)
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    RankBy(RankChoice),
    Job(JobChoice),
    Search(String),
    FreeOnly(bool),
    ShowMine(bool),
    ShowAllAttrs(bool),
    Mode(ValueMode),
    Table(TableMsg),
    Pager(pager::Msg),
    Close,
    Method(bool),
    Go(Route),
    OpenUrl(String),
}

/// The score `rank_by` ranks member `i` by.
fn ranked(data: &StaffData, i: usize, rank_by: RankBy) -> Option<StaffRoleScore> {
    match rank_by {
        RankBy::Best => data.best(i),
        RankBy::Preferred => data.preferred(i),
        RankBy::Role(r) => data.role_score(i, r),
    }
}

/// Every member's index in the table's order (React's sort: names ignore case and accents; numbers
/// tie-break on the name, ascending; the sort is stable).
fn sort_order(data: &StaffData, key: SortKey, asc: bool, rank_by: RankBy) -> Vec<u32> {
    let staff = &data.staff;
    let mut order: Vec<u32> = (0..staff.len() as u32).collect();
    let names = |a: u32, b: u32| compare_names(&staff[a as usize].name, &staff[b as usize].name);
    if key == SortKey::Name {
        order.sort_by(|&a, &b| if asc { names(a, b) } else { names(b, a) });
        return order;
    }
    let values: Vec<f64> = (0..staff.len())
        .map(|i| match key {
            SortKey::Score => ranked(data, i, rank_by).map_or(-1.0, |s| s.score),
            SortKey::Best => data.best(i).map_or(-1.0, |s| s.score),
            SortKey::Attr(k) => staff[i].attributes[k].map_or(-1.0, |r| r.value),
            SortKey::Name => unreachable!(),
        })
        .collect();
    order.sort_by(|&a, &b| {
        let d = values[a as usize] - values[b as usize];
        js_cmp(if asc { d } else { -d }).then_with(|| names(a, b))
    });
    order
}

/// `hay` lowercased contains `q` (already lowercased), without allocating for ASCII.
fn contains_lower(hay: &str, q: &str) -> bool {
    if hay.is_ascii() && q.is_ascii() {
        let (h, n) = (hay.as_bytes(), q.as_bytes());
        return n.is_empty() || h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n));
    }
    hay.to_lowercase().contains(q)
}

/// Rich text sized to its content (`<b>` in semibold ink), for lines in a row.
fn rich_inline<'a, M: Clone + 'static>(parts: Vec<Part>, c: &Colors, size: f32) -> Element<'a, M> {
    fn push<M>(out: &mut Vec<iced::widget::text::Span<'static, M, Font>>, part: &Part, bold: bool, c: &Colors) {
        match part {
            Part::Text(t) => out.push(span(t.clone()).font(if bold { fonts::SEMIBOLD } else { fonts::REGULAR }).color(if bold { c.ink } else { c.muted })),
            Part::Tag(name, children) => children.iter().for_each(|p| push(out, p, bold || name == "b", c)),
        }
    }
    let mut spans: Vec<iced::widget::text::Span<'static, M, Font>> = Vec::new();
    parts.iter().for_each(|p| push(&mut spans, p, false, c));
    rich_text(spans).size(size).into()
}

impl State {
    fn show_mine(ctx: &Ctx) -> bool {
        ctx.store.get(keys::STAFF_SHOW_MY_CLUB) != Some("0")
    }

    fn my_club(ctx: &Ctx) -> Option<&str> {
        ctx.data.staff.source.my_club.as_deref().filter(|c| !c.is_empty())
    }

    fn can_hide_mine(&self, ctx: &Ctx) -> bool {
        self.mine > 0 && !ctx.data.club_only && ctx.data.staff.source.club_only != Some(true)
    }

    /// The fm-scoring roles for the job filter: none for all jobs and jobs without weights.
    fn job_roles(&self) -> Vec<&'static StaffRole> {
        self.job.as_deref().map(roles_for_job).unwrap_or_default()
    }

    /// Attribute columns shown, by group: the ones the scan has, only the job's weighted ones when
    /// a job with weights is picked (unless "Show all attributes").
    fn shown_attrs(&self, ctx: &Ctx) -> Vec<StaffAttributeKey> {
        let job_roles = self.job_roles();
        let narrow = !job_roles.is_empty() && !self.show_all_attrs;
        let weights = weighted_attributes(&job_roles);
        let columns = &ctx.data.staff.columns;
        STAFF_ATTRIBUTE_GROUPS
            .iter()
            .flat_map(|&g| STAFF_ATTRIBUTES.iter().filter(move |a| a.group == g))
            .filter(|a| columns.contains(&a.key) && (!narrow || weights.contains_key(&a.key)))
            .map(|a| a.key)
            .collect()
    }

    /// Sort, then filter.
    fn resort(&mut self, ctx: &Ctx) {
        let started = Instant::now();
        self.sorted = sort_order(&ctx.data.staff, self.sort, self.asc, self.rank_by);
        timing!(started, "sorted {} staff by {:?}", self.sorted.len(), self.sort);
        self.refilter(ctx);
    }

    fn refilter(&mut self, ctx: &Ctx) {
        let started = Instant::now();
        let data = &ctx.data.staff;
        let q = self.query.trim().to_lowercase();
        let hide = !Self::show_mine(ctx) && self.can_hide_mine(ctx);
        let club = Self::my_club(ctx);
        let job = self.job.as_deref();
        self.filtered = if job.is_none() && !self.free_only && !hide && q.is_empty() {
            self.sorted.clone()
        } else {
            self.sorted
                .iter()
                .copied()
                .filter(|&i| {
                    let s = &data.staff[i as usize];
                    job.is_none_or(|j| s.preferred_job == j)
                        && (!self.free_only || is_free_agent(s))
                        && !(hide && club.is_some_and(|c| s.club == c))
                        && (q.is_empty() || contains_lower(&s.name, &q) || contains_lower(&s.club, &q))
                })
                .collect()
        };
        self.sync_sort_arrow(ctx);
        timing!(started, "filtered to {}", self.filtered.len());
    }

    /// The table's arrow follows the sort key (columns move with the job filter).
    fn sync_sort_arrow(&mut self, ctx: &Ctx) {
        let col = match self.sort {
            SortKey::Name => Some(0),
            SortKey::Score => Some(2),
            SortKey::Best => (self.rank_by != RankBy::Best).then_some(3),
            SortKey::Attr(k) => self.shown_attrs(ctx).iter().position(|&a| a == k).map(|p| p + 4),
        };
        self.table.sort = col.map(|c| (c, if self.asc { SortDir::Asc } else { SortDir::Desc }));
    }

    fn sync(&mut self, ctx: &Ctx) {
        if self.generation != ctx.data.generation {
            self.load(ctx);
        }
    }

    /// New datasets: jobs, your club's count, order.
    fn load(&mut self, ctx: &Ctx) {
        let started = Instant::now();
        self.generation = ctx.data.generation;
        self.open = None;
        self.pager.page = 1;
        let data = &ctx.data.staff;
        let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for s in &data.staff {
            if !s.preferred_job.is_empty() {
                *counts.entry(s.preferred_job.as_str()).or_default() += 1;
            }
        }
        let mut jobs: Vec<(String, usize)> = counts.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        jobs.sort_by(|a, b| compare_names(&a.0, &b.0).then_with(|| a.0.cmp(&b.0)));
        self.jobs = jobs;
        self.mine = Self::my_club(ctx).map_or(0, |c| data.staff.iter().filter(|s| s.club == c).count());
        self.resort(ctx);
        timing!(started, "list ready for {} staff", data.len());
    }

    pub fn datasets_changed(&mut self, ctx: &Ctx) -> Task<Message> {
        self.load(ctx);
        self.table.reset()
    }

    /// Back to the first page and the top of the table.
    fn reset_page(&mut self) -> Task<Message> {
        self.pager.page = 1;
        self.table.reset()
    }

    fn page_index(&self, i: usize) -> Option<usize> {
        let range = self.pager.range(self.filtered.len());
        self.filtered.get(range.start + i).filter(|_| range.start + i < range.end).map(|&x| x as usize)
    }

    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        self.sync(ctx);
        match msg {
            Message::RankBy(RankChoice(by, _)) => {
                self.rank_by = by;
                self.sort = SortKey::Score;
                self.asc = false;
                self.resort(ctx);
                self.reset_page().into()
            }
            Message::Job(JobChoice(job, _)) => {
                if job.is_some() {
                    // Score everyone on the job they were filtered by.
                    self.rank_by = RankBy::Preferred;
                    self.sort = SortKey::Score;
                    self.asc = false;
                }
                self.job = job;
                self.resort(ctx);
                self.reset_page().into()
            }
            Message::Search(q) => {
                self.query = q;
                self.refilter(ctx);
                self.reset_page().into()
            }
            Message::FreeOnly(on) => {
                self.free_only = on;
                self.refilter(ctx);
                self.reset_page().into()
            }
            Message::ShowMine(on) => {
                ctx.store.set(keys::STAFF_SHOW_MY_CLUB, if on { "1" } else { "0" });
                self.refilter(ctx);
                self.reset_page().into()
            }
            Message::ShowAllAttrs(on) => {
                self.show_all_attrs = on;
                self.sync_sort_arrow(ctx);
                Action::none()
            }
            Message::Mode(m) => {
                self.mode = m;
                Action::none()
            }
            Message::Table(m) => {
                let len = self.pager.range(self.filtered.len()).len();
                let (task, event) = self.table.update(m, len);
                match event {
                    Some(TableEvent::Sort(col, dir)) => {
                        let key = match col {
                            0 => Some(SortKey::Name),
                            2 => Some(SortKey::Score),
                            3 => Some(SortKey::Best),
                            c if c >= 4 => self.shown_attrs(ctx).get(c - 4).copied().map(SortKey::Attr),
                            _ => None,
                        };
                        if let Some(key) = key {
                            self.sort = key;
                            self.asc = dir == SortDir::Asc;
                            self.resort(ctx);
                            return Action::task(Task::batch([task.map(Message::Table), self.reset_page()]));
                        }
                    }
                    Some(TableEvent::Activate(i)) => self.open = self.page_index(i),
                    _ => {}
                }
                Action::task(task.map(Message::Table))
            }
            Message::Pager(m) => {
                self.pager.update(m, self.filtered.len());
                self.table.reset().into()
            }
            Message::Close => {
                self.open = None;
                Action::none()
            }
            Message::Method(on) => {
                self.method = on;
                Action::none()
            }
            Message::Go(r) => Action::request(Request::Navigate(r)),
            Message::OpenUrl(u) => Action::request(Request::OpenUrl(u)),
        }
    }

    /// Keys no text field took: the table's arrows, Enter to open, Escape to close.
    pub fn key(&mut self, key: &iced::keyboard::Key) -> Task<Message> {
        use iced::keyboard::{Key, key::Named};
        if let Key::Named(Named::Escape) = key {
            self.open = None;
            self.method = false;
            return Task::none();
        }
        let Some(nav) = Nav::from_key(key) else { return Task::none() };
        let len = self.pager.range(self.filtered.len()).len();
        let (task, event) = self.table.key(nav, len);
        match event {
            Some(TableEvent::Activate(i)) => self.open = self.page_index(i),
            Some(TableEvent::Select(i)) if self.open.is_some() => self.open = self.page_index(i),
            _ => {}
        }
        task.map(Message::Table)
    }

    /// Focus the search field (Ctrl+F).
    pub fn focus_search(&self) -> Task<Message> {
        iced::widget::operation::focus(self.search_id.clone())
    }

    /// A test command (feature `automation`): `rank <role id|best|preferred>`, `job <name|all>`,
    /// `search <text>`, `free 0|1`, `mine 0|1`, `allattrs 0|1`, `mode words|numbers`,
    /// `sort <column>`, `pagesize <n|all>`, `page <n>`, `open <row>`, `close`, `method 0|1`.
    pub fn automation(&self, cmd: &str) -> Option<Message> {
        let (verb, arg) = cmd.split_once(' ').unwrap_or((cmd, ""));
        let on = arg == "1";
        Some(match verb {
            "rank" => Message::RankBy(RankChoice(
                match arg {
                    "best" => RankBy::Best,
                    "preferred" => RankBy::Preferred,
                    id => RankBy::Role(STAFF_ROLES.iter().position(|r| r.id == id)?),
                },
                String::new(),
            )),
            "job" => Message::Job(JobChoice((arg != "all").then(|| arg.to_string()), String::new())),
            "search" => Message::Search(arg.to_string()),
            "free" => Message::FreeOnly(on),
            "mine" => Message::ShowMine(on),
            "allattrs" => Message::ShowAllAttrs(on),
            "mode" => Message::Mode(if arg == "numbers" { ValueMode::Numbers } else { ValueMode::Words }),
            "sort" => Message::Table(TableMsg::Header(arg.parse().ok()?, if arg == "0" { SortDir::Asc } else { SortDir::Desc })),
            "pagesize" => Message::Pager(pager::Msg::Size(if arg == "all" { pager::PageSize::All } else { pager::PageSize::Rows(arg.parse().ok()?) })),
            "page" => Message::Pager(pager::Msg::Page(arg.parse().ok()?)),
            "open" => Message::Table(TableMsg::Click(arg.parse().ok()?)),
            "close" => Message::Close,
            "method" => Message::Method(on),
            _ => return None,
        })
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let data = &ctx.data.staff;
        let back = cells::icon_button(StaffIcon::ArrowRight, tr.t("staff.list.bestBackroom"), theme::button_outline, false, true, dir).on_press(Message::Go(Route::Backroom));
        let intro = widgets::para_muted(tr.t("staff.list.intro"), dir).size(theme::TEXT).into();
        let mut col = column![page_header(tr.t("staff.list.title"), Some(intro), Some(back.into()), dir)].spacing(16).width(Length::Fill).height(Length::Fill);

        if data.is_empty() || self.generation != ctx.data.generation {
            col = col.push(panel(rich::muted(tr.parts("staff.noImport.desktop", &[]), vec![], ctx.colors(), theme::SM, dir)).padding([24, 16]));
            return frame(col);
        }

        let mut list = column![self.filters(ctx)].width(Length::Fill).height(Length::Fill);
        if let Some(bar) = self.job_bar(ctx) {
            list = list.push(widgets::hr()).push(bar);
        }
        if let RankBy::Role(r) = self.rank_by {
            let role = &STAFF_ROLES[r];
            let parts = tr.parts("staff.list.rankRole", &[("role", s(copy::role_name(tr, role))), ("summary", s(copy::role_summary(tr, role)))]);
            list = list.push(widgets::hr()).push(container(rich::muted(parts, vec![], ctx.colors(), theme::SMALL, dir)).padding([8, 16]));
        }
        list = list.push(widgets::hr()).push(container(self.table(ctx)).height(Length::Fill));
        list = list.push(widgets::hr()).push(container(pager::view(&self.pager, self.filtered.len(), tr, ctx.colors(), dir).map(Message::Pager)).padding([10, 16]));
        col = col.push(panel(list).height(Length::Fill));
        let method = widgets::button::link(tr.t("staff.list.method.title")).on_press(Message::Method(true));
        col = col.push(container(method).width(Length::Fill).align_x(dir.start()));

        let screen = frame(col);
        if self.method {
            return overlay::modal(screen, self.method_view(ctx), Message::Method(false), 760.0);
        }
        match self.open.filter(|&i| i < data.len()) {
            Some(i) => {
                let panel = detail::view(ctx, i, self.rank_by, self.mode, Message::Close);
                overlay::side_panel(screen, panel, Message::Close, detail::WIDTH, dir)
            }
            None => screen,
        }
    }

    fn filters<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let labelled = |label: String, field: Element<'a, Message>| -> Element<'a, Message> {
            column![widgets::small(label), field].spacing(4).align_x(dir.start()).into()
        };

        let mut ranks = vec![RankChoice(RankBy::Best, tr.t("staff.bestRole")), RankChoice(RankBy::Preferred, tr.t("staff.preferredJob"))];
        ranks.extend(STAFF_ROLES.iter().enumerate().map(|(i, r)| RankChoice(RankBy::Role(i), copy::role_name(tr, r))));
        let rank_sel = ranks.iter().find(|c| c.0 == self.rank_by).cloned();
        let rank = pick_list(ranks, rank_sel, Message::RankBy).text_size(theme::SM).padding([7, 10]).style(theme::select).menu_style(theme::menu);

        let mut jobs = vec![JobChoice(None, tr.t("staff.list.allJobs"))];
        jobs.extend(self.jobs.iter().map(|(j, n)| JobChoice(Some(j.clone()), format!("{j} ({})", tr.int(*n as f64)))));
        let job_sel = jobs.iter().find(|c| c.0 == self.job).cloned().or_else(|| self.job.clone().map(|j| JobChoice(Some(j.clone()), j)));
        let job = pick_list(jobs, job_sel, Message::Job).text_size(theme::SM).padding([7, 10]).style(theme::select).menu_style(theme::menu);

        let search = text_input(&tr.t("staff.list.searchPlaceholder"), &self.query)
            .id(self.search_id.clone())
            .on_input(Message::Search)
            .size(theme::SM)
            .padding([7, 10])
            .width(240)
            .align_x(dir.start())
            .style(theme::field);

        let check = |label: String, on: bool, f: fn(bool) -> Message| -> Element<'a, Message> {
            let b = iced::widget::checkbox(on).size(16).style(theme::check).on_toggle(f);
            container(dir.row([b.into(), widgets::sm(label).into()]).spacing(8).align_y(Alignment::Center)).height(36).center_y(Length::Fixed(36.0)).into()
        };
        let modes = [(ValueMode::Words, tr.t("staff.list.words")), (ValueMode::Numbers, tr.t("staff.list.numbers"))];

        let mut items = vec![
            labelled(tr.t("staff.list.rankBy"), rank.into()),
            labelled(tr.t("staff.preferredJob"), job.into()),
            labelled(tr.t("staff.list.search"), search.into()),
            check(tr.t("staff.list.freeAgentsOnly"), self.free_only, Message::FreeOnly),
        ];
        if self.can_hide_mine(ctx) {
            let mine = check(tr.f("staff.list.showMine", &[("count", num(self.mine as f64))]), Self::show_mine(ctx), Message::ShowMine);
            let club = Self::my_club(ctx).unwrap_or_default().to_string();
            items.push(cells::tip(mine, tr.f("staff.list.myClubTitle", &[("club", s(club))])));
        }
        items.push(labelled(tr.t("staff.list.ratingsAs"), segmented::view(&modes, self.mode, Message::Mode, widgets::button::Size::Md, dir)));
        let count = rich_inline(
            tr.parts("staff.list.count", &[("shown", num(self.filtered.len() as f64)), ("total", num(ctx.data.staff.len() as f64))]),
            ctx.colors(),
            theme::SM,
        );
        items.push(container(count).height(36).center_y(Length::Fixed(36.0)).into());
        container(dir.row(items).spacing(16).align_y(Alignment::End).wrap().vertical_spacing(12).align_x(dir.start())).padding([12, 16]).width(Length::Fill).into()
    }

    /// What a job filter scores on (and the "Show all attributes" box).
    fn job_bar<'a>(&'a self, ctx: &'a Ctx) -> Option<Element<'a, Message>> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let job = self.job.clone()?;
        let roles = self.job_roles();
        let c = ctx.colors();
        let mut parts = if roles.is_empty() {
            tr.parts("staff.list.jobNoWeights", &[("job", s(job))])
        } else {
            let count = weighted_attributes(&roles).len() as f64;
            let mut p = if roles.len() == 1 {
                tr.parts("staff.list.jobScoredAsOne", &[("job", s(job)), ("role", s(copy::role_name(tr, roles[0])))])
            } else {
                let names: Vec<String> = roles.iter().map(|r| copy::role_short_name(tr, r)).collect();
                tr.parts("staff.list.jobScoredAsBest", &[("job", s(job)), ("roles", s(tr.list(&names)))])
            };
            let key = if self.show_all_attrs { "staff.list.jobBoldWeighted" } else { "staff.list.jobShowingWeighted" };
            p.push(Part::Text(" ".into()));
            p.extend(tr.parts(key, &[("count", num(count))]));
            p
        };
        parts.retain(|p| !matches!(p, Part::Text(t) if t.is_empty()));
        let text = rich::muted(parts, vec![], c, theme::SMALL, dir);
        let mut items = vec![text];
        if !roles.is_empty() {
            let b = iced::widget::checkbox(self.show_all_attrs).size(16).style(theme::check).on_toggle(Message::ShowAllAttrs);
            items.push(dir.row([b.into(), widgets::sm(tr.t("staff.list.showAllAttributes")).wrapping(iced::widget::text::Wrapping::None).into()]).spacing(8).align_y(Alignment::Center).into());
        }
        Some(container(dir.row(items).spacing(16).align_y(Alignment::Center)).padding([8, 16]).width(Length::Fill).into())
    }

    fn table<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let data = &ctx.data.staff;
        let range = self.pager.range(self.filtered.len());
        let rows = &self.filtered[range];
        let rank_by = self.rank_by;
        let mode = self.mode;
        let t = copy::thresholds(ctx);

        // Columns in bold: the ranked role's weights, or the job's.
        let weights: Vec<(StaffAttributeKey, f64)> = match rank_by {
            RankBy::Role(r) => STAFF_ROLES[r].weights.to_vec(),
            RankBy::Preferred => weighted_attributes(&self.job_roles()).into_iter().collect(),
            RankBy::Best => Vec::new(),
        };
        let score_label = match rank_by {
            RankBy::Role(r) => copy::role_name(tr, &STAFF_ROLES[r]),
            RankBy::Preferred => tr.t("staff.preferredJob"),
            RankBy::Best => tr.t("staff.bestRole"),
        };
        let member = move |i: usize| &data.staff[rows[i] as usize];
        let free_agent = tr.t("staff.freeAgent");
        let mut cols = vec![
            Column::new(tr.t("staff.list.name"), Width::Px(240.0)).sortable().ascending_first().cell(move |i| {
                let m = member(i);
                let mut sub = if m.club.is_empty() { free_agent.clone() } else { m.club.clone() };
                if !m.personality.is_empty() {
                    sub = format!("{sub} \u{b7} {}", m.personality);
                }
                column![table::cell_strong(m.name.clone()), table::cell_small(sub).size(theme::TINY)].spacing(1).align_x(dir.start()).into()
            }),
            Column::new(tr.t("staff.list.job"), Width::Px(160.0)).cell(move |i| {
                let j = &member(i).preferred_job;
                table::cell_small(if j.is_empty() { "\u{2013}".to_string() } else { j.clone() }).style(theme::ink).into()
            }),
            Column::new(score_label, Width::Px(150.0)).end().sortable().tip(tr.t("staff.list.scoreTitle")).cell(move |i| {
                let sc = ranked(data, rows[i] as usize, rank_by);
                cells::score(tr, sc.as_ref(), StampSize::Sm, dir)
            }),
        ];
        let best = Column::new(if rank_by == RankBy::Best { tr.t("fm.terms.role") } else { tr.t("staff.bestRole") }, Width::Px(210.0)).cell(move |i| {
            let Some(b) = data.best(rows[i] as usize) else { return cells::dash() };
            let name = table::cell_small(copy::role_name(tr, b.role)).style(theme::ink);
            if rank_by == RankBy::Best {
                name.into()
            } else {
                dir.row([name.into(), table::cell_small(copy::score(tr, b.score)).into()]).spacing(4).into()
            }
        });
        cols.push(if rank_by == RankBy::Best { best } else { best.sortable() });
        for k in self.shown_attrs(ctx) {
            let weight = weights.iter().find(|(a, _)| *a == k).map(|(_, w)| *w);
            let name = copy::attribute_name(tr, k);
            let tip = match weight {
                Some(w) => tr.f("staff.list.attributeWeight", &[("label", s(name)), ("weight", num(w))]),
                None => name,
            };
            cols.push(
                Column::new(copy::attribute_abbr(tr, k), Width::Px(60.0))
                    .center()
                    .sortable()
                    .group(copy::attribute_group(tr, k.def().group))
                    .tip(tip)
                    .strong(weight.is_some())
                    .cell(move |i| cells::rating(member(i).attributes[k].as_ref(), mode, &t)),
            );
        }
        table::view(&self.table, rows.len(), cols, Message::Table, dir)
    }

    /// "How staff are scored": the rating words and the role weights' source.
    fn method_view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let t = copy::thresholds(ctx);
        let bands: Vec<Element<'a, Message>> = STAFF_RATING_BANDS
            .iter()
            .map(|b| {
                let r = StaffRating { band: b, value: b.value, exact: false };
                dir.row([cells::rating(Some(&r), ValueMode::Words, &t), widgets::sm(format!("{} {}", b.word, copy::band_range(b.min, b.max))).into()]).spacing(6).align_y(Alignment::Center).into()
            })
            .collect();
        let head = dir
            .row([
                widgets::section_title(tr.t("staff.list.method.title")).width(Length::Fill).align_x(dir.text_start()).into(),
                widgets::button::icon(crate::icons::Icon::X, widgets::button::Kind::Icon, widgets::button::Size::Sm).on_press(Message::Method(false)).into(),
            ])
            .align_y(Alignment::Center);
        column![
            head,
            widgets::para_muted(tr.t("staff.list.method.words"), dir).size(theme::SM),
            dir.row(bands).spacing(16).wrap().vertical_spacing(8).align_x(dir.start()),
            rich::muted(tr.parts("staff.list.method.roles", &[]), vec![("link", Message::OpenUrl(FM_SCORING.into()))], ctx.colors(), theme::SM, dir),
        ]
        .spacing(12)
        .into()
    }
}

/// The screen's frame: centred, at most 1280 wide, filling the height (the table scrolls).
fn frame<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(container(content).max_width(1280).height(Length::Fill)).padding([24, 20]).center_x(Length::Fill).height(Length::Fill).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datasets::StaffData;
    use scoutreporter_core::staff::staff_parser::parse_staff_csv;
    use scoutreporter_core::staff::staff_roles::score_staff;
    use scoutreporter_core::storage::ImportSource;

    fn fixture() -> StaffData {
        let csv = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../packages/core/fixtures/staff.csv"));
        let r = parse_staff_csv(csv);
        StaffData::new(r.staff, r.columns, ImportSource::default())
    }

    #[test]
    fn sorts_as_the_web_app() {
        let d = fixture();
        let order = sort_order(&d, SortKey::Score, false, RankBy::Best);
        let scores: Vec<f64> = order.iter().map(|&i| score_staff(&d.staff[i as usize]).best.map_or(-1.0, |s| s.score)).collect();
        assert!(scores.windows(2).all(|w| w[0] >= w[1]));
        // Ties in score are in name order, ascending, whichever way the scores go.
        let asc = sort_order(&d, SortKey::Score, true, RankBy::Best);
        for o in [&order, &asc] {
            for w in o.windows(2) {
                let (a, b) = (&d.staff[w[0] as usize], &d.staff[w[1] as usize]);
                if d.best(w[0] as usize).map(|s| s.score) == d.best(w[1] as usize).map(|s| s.score) {
                    assert!(compare_names(&a.name, &b.name).is_le());
                }
            }
        }
        let names = sort_order(&d, SortKey::Name, true, RankBy::Best);
        assert!(names.windows(2).all(|w| compare_names(&d.staff[w[0] as usize].name, &d.staff[w[1] as usize].name).is_le()));
        let scout = STAFF_ROLES.iter().position(|r| r.id == "scout").unwrap();
        let by_scout = sort_order(&d, SortKey::Score, false, RankBy::Role(scout));
        let first = score_staff(&d.staff[by_scout[0] as usize]).by_role["scout"].score;
        assert!(d.staff.iter().all(|s| score_staff(s).by_role.get("scout").is_none_or(|r| r.score <= first)));
    }

    /// Side by side with the web app on a real scan: what the screens show, as JSON (compared with
    /// the TS core's output by hand). `SR_SBS_SCANS=<scans folder> SR_SBS_ID=<scan id>
    /// SR_SBS_OUT=<file> cargo test --release -p scoutreporter-desktop side_by_side -- --ignored`
    #[test]
    #[ignore]
    fn side_by_side() {
        use crate::datasets::{LoadRequest, load};
        use crate::screens::backroom::{Outcome, Settings, compute};
        use scoutreporter_core::staff::backroom::backroom_presets;
        let var = |k: &str| std::env::var(k).unwrap();
        let data = load(std::path::Path::new(&var("SR_SBS_SCANS")), &LoadRequest { id: var("SR_SBS_ID"), ..Default::default() }).unwrap();
        let d = &data.staff;
        let r = |x: Option<StaffRoleScore>| x.map(|x| serde_json::json!([x.role.id, x.score]));
        let ids = |o: Vec<u32>| o.into_iter().map(|i| d.staff[i as usize].unique_id.clone()).collect::<Vec<_>>();
        let scout = STAFF_ROLES.iter().position(|r| r.id == "scout").unwrap();
        let started = Instant::now();
        let order_best = sort_order(d, SortKey::Score, false, RankBy::Best);
        eprintln!("sort {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
        let mut backroom = serde_json::Map::new();
        for p in backroom_presets() {
            for (k, free, pref) in [("default", false, false), ("freeAgents", true, false), ("preferredJob", false, true)] {
                let s = Settings::from_json(Some(&serde_json::json!({ "counts": p.counts, "freeAgentsOnly": free, "preferredJobOnly": pref }).to_string()));
                let started = Instant::now();
                let out = compute(d, &s);
                eprintln!("backroom {}/{k} {:.1} ms", p.id, started.elapsed().as_secs_f64() * 1000.0);
                backroom.insert(
                    format!("{}/{k}", p.id),
                    match out {
                        Outcome::Ok { picks, total_score } => serde_json::json!({ "kind": "ok", "total": total_score, "picks": picks.iter().map(|x| serde_json::json!([x.role.id, d.staff[x.index].unique_id, x.score, x.locked])).collect::<Vec<_>>() }),
                        Outcome::Short(roles) => serde_json::json!({ "kind": "short", "roles": roles.iter().map(|x| serde_json::json!([x.role.id, x.wanted, x.eligible])).collect::<Vec<_>>() }),
                        Outcome::Empty => serde_json::json!({ "kind": "empty" }),
                    },
                );
            }
        }
        let out = serde_json::json!({
            "staff": (0..d.len()).map(|i| serde_json::json!({ "id": d.staff[i].unique_id, "best": r(d.best(i)), "preferred": r(d.preferred(i)), "all": d.scores(i).all.len() })).collect::<Vec<_>>(),
            "orderBest": ids(order_best),
            "orderScout": ids(sort_order(d, SortKey::Score, false, RankBy::Role(scout))),
            "orderName": ids(sort_order(d, SortKey::Name, true, RankBy::Best)),
            "backroom": backroom,
        });
        std::fs::write(var("SR_SBS_OUT"), out.to_string()).unwrap();
    }

    #[test]
    fn search_ignores_case() {
        assert!(contains_lower("Jürgen KLOPP", "klopp"));
        assert!(contains_lower("Jürgen KLOPP", "jürgen"));
        assert!(!contains_lower("Pep", "klopp"));
        assert!(contains_lower("anything", ""));
    }
}
