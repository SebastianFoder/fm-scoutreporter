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
pub mod flow;
pub mod pager;
pub mod text;

use std::fmt;
use std::time::Instant;

use iced::widget::{Id, column, container, pick_list, rich_text, span, text_input};
use iced::{Alignment, Element, Font, Length, Task};
use scoutreporter_core::staff::staff_attributes::{STAFF_ATTRIBUTE_GROUPS, STAFF_ATTRIBUTES, STAFF_RATING_BANDS, StaffAttributeKey, StaffRating};
use scoutreporter_core::staff::staff_parser::{StaffMember, is_free_agent};
use scoutreporter_core::staff::staff_roles::{STAFF_ROLES, StaffRole, StaffRoleScore, roles_for_job, weighted_attributes};
use scoutreporter_core::text::compare_names;
use scoutreporter_core::util::js_cmp;
use unicode_normalization::char::decompose_canonical;
use scoutreporter_i18n::Part;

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
use crate::widgets::{self, overlay, page, page_header, panel, rich, segmented};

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
/// Room for the scrolling table's vertical scrollbar at the right edge ("All" rows), so it does not
/// cover the last column (the first one right to left).
const SCROLLBAR_ROOM: f32 = table::SCROLLBAR_ROOM;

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
            table: TableState::new(ROW_HEIGHT).in_page(),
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

/// Secondary and tertiary weights of a name for `locale_tie`: per character, its accents (ICU root
/// order of the combining marks; 0 for none) and whether it is upper case.
fn accent_case_keys(s: &str) -> (Vec<u8>, Vec<u8>) {
    let (mut accents, mut cases) = (Vec::with_capacity(s.len()), Vec::with_capacity(s.len()));
    for c in s.chars() {
        // Zero-width characters weigh nothing (as in `compare_names`).
        if matches!(c, '\u{200b}'..='\u{200f}' | '\u{feff}' | '\u{ad}') || c.is_control() {
            continue;
        }
        let upper = c.is_uppercase() as u8;
        // ß reads as "ss" with an accent of its own, after every combining mark ("Weiss" before
        // "Weisś" before "Weiß").
        if matches!(c, 'ß' | 'ẞ') {
            accents.extend([0, 100, 0]);
            cases.extend([upper, 0, upper]);
            continue;
        }
        decompose_canonical(c, |d| match mark_rank(d) {
            Some(r) => {
                accents.push(2 * r);
                cases.push(0);
            }
            None => {
                accents.push(0);
                cases.push(upper);
                if let Some(r) = letter_accent(d) {
                    accents.push(r);
                    cases.push(0);
                }
            }
        });
    }
    (accents, cases)
}

/// A combining mark's place in ICU's root secondary order (taken from `Intl.Collator`).
fn mark_rank(c: char) -> Option<u8> {
    Some(match c as u32 {
        0x332 => 1,
        0x313 | 0x343 => 2,
        0x314 => 3,
        0x301 | 0x341 => 4,
        0x300 | 0x340 => 5,
        0x306 => 6,
        0x302 => 7,
        0x30c => 8,
        0x30a => 9,
        0x342 => 10,
        0x308 => 11,
        0x344 => 12,
        0x30b => 13,
        0x303 => 14,
        0x307 => 15,
        0x338 => 16,
        0x327 => 17,
        0x328 => 18,
        0x304 => 19,
        0x30d | 0x30e | 0x312 | 0x315 | 0x31a | 0x33d..=0x33f | 0x346 | 0x34a..=0x34c | 0x350..=0x352 | 0x357 | 0x35b | 0x35d | 0x35e => 20,
        0x316..=0x319 | 0x31c..=0x320 | 0x329 | 0x32a..=0x32c | 0x32f | 0x333 | 0x33a..=0x33c | 0x347..=0x349 | 0x34d | 0x34e | 0x353..=0x356 | 0x359 | 0x35a | 0x35c | 0x35f | 0x362 => 21,
        0x336 | 0x337 => 22,
        0x335 => 23,
        0x305 => 24,
        0x309 => 25,
        0x30f => 26,
        0x310 => 27,
        0x311 => 28,
        0x31b => 29,
        0x321 => 30,
        0x322 => 31,
        0x323 => 32,
        0x324 => 33,
        0x325 => 34,
        0x326 => 35,
        0x32d => 36,
        0x32e => 37,
        0x330 => 38,
        0x331 => 39,
        0x334 => 40,
        0x339 => 41,
        0x345 => 42,
        0x358 => 43,
        0x360 => 44,
        0x361 => 45,
        _ => return None,
    })
}

/// The accent of letters with no decomposition that read as a plain letter (ø is o with a
/// stroke), in `accent_case_keys`' scale.
fn letter_accent(c: char) -> Option<u8> {
    Some(match c {
        'ø' | 'Ø' => 32,
        'đ' | 'Đ' | 'ħ' | 'Ħ' | 'ł' | 'Ł' => 46,
        'ð' | 'Ð' | 'ŀ' | 'Ŀ' | 'ſ' => 91,
        _ => return None,
    })
}

/// `localeCompare` between names `compare_names` finds equal: accents first ("Jose" before
/// "José", "Muller" before "Müller"), then case (lower before upper).
fn locale_tie(a: &str, b: &str) -> std::cmp::Ordering {
    if a == b {
        return std::cmp::Ordering::Equal;
    }
    let (ka, kb) = (accent_case_keys(a), accent_case_keys(b));
    ka.0.cmp(&kb.0).then_with(|| ka.1.cmp(&kb.1))
}

/// Names in `localeCompare` order (ICU root): `compare_names`, then accents and case.
fn locale_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    compare_names(a, b).then_with(|| locale_tie(a, b))
}

/// Every member's index in the table's order (React's sort: names ignore case and accents; numbers
/// tie-break on the name with `localeCompare`, ascending; the sort is stable).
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
        js_cmp(if asc { d } else { -d }).then_with(|| locale_cmp(&staff[a as usize].name, &staff[b as usize].name))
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
        jobs.sort_by(|a, b| locale_cmp(&a.0, &b.0).then_with(|| a.0.cmp(&b.0)));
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
                // Pages lie in the page (the website's layout); "All" scrolls inside the table.
                self.table.set_in_page(self.pager.size != pager::PageSize::All);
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
        let back = widgets::button::onward(tr.t("staff.list.bestBackroom"), widgets::button::Kind::Outline, widgets::button::Size::Md, dir).on_press(Message::Go(Route::Backroom));
        let intro = widgets::para_muted(tr.t("staff.list.intro"), dir).size(theme::TEXT).into();
        // A page of rows lies in the scrolling page with "How staff are scored" under it, as on the
        // website; "All" rows scroll inside the table, which fills the window, and the method opens
        // in a dialog.
        let in_page = self.table.is_in_page();
        let fill = if in_page { Length::Shrink } else { Length::Fill };
        let mut col = column![page_header(tr.t("staff.list.title"), Some(intro), Some(back.into()), dir)].spacing(20).width(Length::Fill).height(fill);

        if data.is_empty() || self.generation != ctx.data.generation {
            col = col.push(crate::screens::placeholder::no_import(ctx, "staff.noImport.desktop"));
            return page(col, 1280.0);
        }

        let mut list = column![self.filters(ctx)].width(Length::Fill).height(fill);
        if let Some(bar) = self.job_bar(ctx) {
            list = list.push(widgets::hr()).push(bar);
        }
        if let RankBy::Role(r) = self.rank_by {
            let role = &STAFF_ROLES[r];
            let parts = tr.parts("staff.list.rankRole", &[("role", s(copy::role_name(tr, role))), ("summary", s(copy::role_summary(tr, role)))]);
            list = list.push(widgets::hr()).push(container(rich::muted(parts, vec![], ctx.colors(), theme::SMALL, dir)).padding([8, 16]));
        }
        list = list.push(widgets::hr()).push(container(self.table(ctx)).height(fill));
        list = list.push(widgets::hr()).push(container(pager::view(&self.pager, self.filtered.len(), tr, ctx.colors(), dir).map(Message::Pager)).padding([12, 16]));
        col = col.push(panel(list).height(fill));
        let screen = if in_page {
            page(col.push(container(container(self.method_section(ctx)).max_width(768)).width(Length::Fill).align_x(dir.start())), 1280.0)
        } else {
            let method = widgets::button::link(tr.t("staff.list.method.title")).on_press(Message::Method(true));
            frame(col.push(container(method).width(Length::Fill).align_x(dir.start())))
        };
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
        items.push(container(count).padding(iced::Padding { bottom: 8.0, ..Default::default() }).into());
        container(flow::flow(items).spacing(16.0, 12.0).last_at_end().rtl(dir.rtl)).padding([12, 16]).width(Length::Fill).into()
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

    /// The table, its columns widened to fill the width when they leave room (`w-full`).
    fn table<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let height = if self.table.is_in_page() { Length::Shrink } else { Length::Fill };
        iced::widget::responsive(move |size| self.table_in(ctx, size.width)).height(height).into()
    }

    fn table_in<'a>(&'a self, ctx: &'a Ctx, room: f32) -> Element<'a, Message> {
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
        // Right to left the first column is under the scrollbar: room at its start.
        let in_page = self.table.is_in_page();
        let room_rtl = if dir.rtl && !in_page { SCROLLBAR_ROOM } else { 0.0 };
        let free_agent = tr.t("staff.freeAgent");
        let sorted_col = self.table.sort.map(|(c, _)| c);
        // Text columns as wide as the page's widest text (the website's table sizes them so),
        // fixed widths for long pages.
        let fits = rows.len() <= FIT_ROWS;
        let header = |label: &str, col: usize| table::header_label_width(label) + 2.0 * table::CELL_PAD + if sorted_col == Some(col) { table::SORT_ARROW_W } else { 0.0 };
        let widest = |f: &dyn Fn(&StaffMember) -> f32| rows.iter().map(|&i| f(&data.staff[i as usize])).fold(0.0, f32::max) + 2.0 * table::CELL_PAD;
        let sub_line = |m: &StaffMember| -> String {
            let sub = if m.club.is_empty() { free_agent.clone() } else { m.club.clone() };
            if m.personality.is_empty() { sub } else { format!("{sub} \u{b7} {}", m.personality) }
        };
        let (name_w, job_w, role_w) = if fits {
            let name = widest(&|m| widgets::text_width(&m.name, theme::SM, fonts::SEMIBOLD).max(widgets::text_width(&sub_line(m), theme::TINY, fonts::REGULAR)));
            let job = widest(&|m| widgets::text_width(if m.preferred_job.is_empty() { "\u{2013}" } else { &m.preferred_job }, theme::SMALL, fonts::REGULAR));
            let role = rows
                .iter()
                .filter_map(|&i| data.best(i as usize))
                .map(|b| {
                    let name = widgets::text_width(&copy::role_name(tr, b.role), theme::SMALL, fonts::REGULAR);
                    if rank_by == RankBy::Best { name } else { name + 4.0 + widgets::text_width(&copy::score(tr, b.score), theme::SMALL, fonts::REGULAR) }
                })
                .fold(0.0, f32::max)
                + 2.0 * table::CELL_PAD;
            (name, job, role)
        } else {
            (240.0, 160.0, 210.0)
        };
        let best_label = if rank_by == RankBy::Best { tr.t("fm.terms.role") } else { tr.t("staff.bestRole") };
        let name_w = name_w.max(header(&tr.t("staff.list.name"), 0)).ceil() + room_rtl;
        let job_w = job_w.max(header(&tr.t("staff.list.job"), 1)).ceil();
        let score_w = SCORE_CELL.max(header(&score_label, 2)).ceil();
        let role_w = role_w.max(header(&best_label, 3)).ceil();
        let mut cols = vec![
            Column::new(tr.t("staff.list.name"), Width::Px(name_w)).sortable().ascending_first().cell(move |i| {
                let m = member(i);
                let mut sub = if m.club.is_empty() { free_agent.clone() } else { m.club.clone() };
                if !m.personality.is_empty() {
                    sub = format!("{sub} \u{b7} {}", m.personality);
                }
                let who = column![table::cell_strong(m.name.clone()), table::cell_small(sub).size(theme::TINY)].spacing(1).align_x(dir.start());
                container(who).padding(dir.pad_start(room_rtl)).into()
            }),
            Column::new(tr.t("staff.list.job"), Width::Px(job_w)).cell(move |i| {
                let j = &member(i).preferred_job;
                table::cell_small(if j.is_empty() { "\u{2013}".to_string() } else { j.clone() }).style(theme::ink).into()
            }),
            Column::new(score_label, Width::Px(score_w)).end().sortable().tip(tr.t("staff.list.scoreTitle")).cell(move |i| {
                let sc = ranked(data, rows[i] as usize, rank_by);
                cells::score_with_tip(tr, sc.as_ref(), StampSize::Sm, dir)
            }),
        ];
        let best = Column::new(best_label, Width::Px(role_w)).cell(move |i| {
            let Some(b) = data.best(rows[i] as usize) else { return cells::dash() };
            let name = table::cell_small(copy::role_name(tr, b.role)).style(theme::ink);
            if rank_by == RankBy::Best {
                name.into()
            } else {
                dir.row([name.into(), table::cell_small(copy::score(tr, b.score)).into()]).spacing(4).into()
            }
        });
        cols.push(if rank_by == RankBy::Best { best } else { best.sortable() });
        let mut prev_group = None;
        for (n, k) in self.shown_attrs(ctx).into_iter().enumerate() {
            let weight = weights.iter().find(|(a, _)| *a == k).map(|(_, w)| *w);
            let name = copy::attribute_name(tr, k);
            let tip = match weight {
                Some(w) => tr.f("staff.list.attributeWeight", &[("label", s(name)), ("weight", num(w))]),
                None => name,
            };
            let group = k.def().group;
            let first = prev_group != Some(group);
            prev_group = Some(group);
            let abbr = copy::attribute_abbr(tr, k);
            let head = AttrHead { abbr: &abbr, strong: weight.is_some(), sorted: sorted_col == Some(n + 4), first };
            let width = attr_width(&head, k, rows, data, mode);
            cols.push(
                Column::new(abbr.clone(), Width::Px(width))
                    .center()
                    .sortable()
                    .group(copy::attribute_group(tr, group))
                    .tip(tip)
                    .strong(weight.is_some())
                    .border_start(first)
                    .pad(ATTR_PAD)
                    .cell(move |i| cells::rating_with_tip(tr, member(i).attributes[k].as_ref(), mode, &t)),
            );
        }
        if !in_page && !dir.rtl {
            cols.push(Column::new("", Width::Px(SCROLLBAR_ROOM)).pad(0.0));
        }
        // Extra room goes to every column by its width, as an auto-sized table spreads it.
        let total: f32 = cols.iter().map(|c| if let Width::Px(w) = c.width { w } else { 0.0 }).sum();
        if total > 0.0 && room > total {
            let scale = room / total;
            for c in &mut cols {
                if let Width::Px(w) = c.width {
                    c.width = Width::Px((w * scale).floor());
                }
            }
        }
        table::view(&self.table, rows.len(), cols, Message::Table, dir)
    }

    /// "How staff are scored" under the table (the website's section).
    fn method_section<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let title = widgets::section_title(ctx.tr.t("staff.list.method.title")).width(Length::Fill).align_x(ctx.dir.text_start());
        column![title, self.method_body(ctx)].spacing(10).into()
    }

    /// "How staff are scored" in a dialog.
    fn method_view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let (tr, dir) = (&ctx.tr, ctx.dir);
        let head = dir
            .row([
                widgets::section_title(tr.t("staff.list.method.title")).width(Length::Fill).align_x(dir.text_start()).into(),
                widgets::button::icon(crate::icons::Icon::X, widgets::button::Kind::Icon, widgets::button::Size::Sm).on_press(Message::Method(false)).into(),
            ])
            .align_y(Alignment::Center);
        column![head, self.method_body(ctx)].spacing(12).into()
    }

    /// The rating words and the role weights' source.
    fn method_body<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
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
        column![
            widgets::para_muted(tr.t("staff.list.method.words"), dir).size(theme::SM),
            flow::flow(bands).spacing(16.0, 6.0).rtl(dir.rtl),
            rich::muted(tr.parts("staff.list.method.roles", &[]), vec![("link", Message::OpenUrl(FM_SCORING.into()))], ctx.colors(), theme::SM, dir),
        ]
        .spacing(12)
        .into()
    }
}

/// Pages up to this long size their columns to their text.
const FIT_ROWS: usize = 200;

/// A score cell: "20.0", the asterisk and the grade stamp.
const SCORE_CELL: f32 = 100.0;

/// Body cell padding of the attribute columns (`px-1`).
const ATTR_PAD: f32 = 4.0;

/// An attribute column's header.
struct AttrHead<'s> {
    abbr: &'s str,
    strong: bool,
    sorted: bool,
    /// First of its group (the group line at its start).
    first: bool,
}

/// An attribute column as wide as its widest content, as the website's table sizes it: the header
/// (with the sort arrow when sorted) or the widest rating on the page (every word or range for
/// long pages), plus the group line.
fn attr_width(head: &AttrHead, k: StaffAttributeKey, rows: &[u32], data: &StaffData, mode: ValueMode) -> f32 {
    let label = if head.strong { widgets::text_width(head.abbr, table::HEADER_TEXT, fonts::CONDENSED_HEAVY) } else { table::header_label_width(head.abbr) };
    let header = label + 2.0 * table::CELL_PAD + if head.sorted { table::SORT_ARROW_W } else { 0.0 };
    let widest = if rows.len() <= FIT_ROWS {
        rows.iter().filter_map(|&i| data.staff[i as usize].attributes[k].as_ref()).map(|r| cells::chip_width(&copy::rating_text(r, mode))).fold(0.0, f32::max)
    } else {
        STAFF_RATING_BANDS
            .iter()
            .map(|b| cells::chip_width(&copy::rating_text(&StaffRating { band: b, value: b.value, exact: false }, mode)))
            .fold(0.0, f32::max)
    };
    // A dash for missing ratings.
    let cell = widest.max(widgets::text_width("\u{2013}", theme::SMALL, fonts::REGULAR)) + 2.0 * ATTR_PAD;
    header.max(cell).ceil() + if head.first { 1.0 } else { 0.0 }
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
    fn names_tie_as_locale_compare() {
        // Orders from Node's `Array.sort` with `localeCompare`.
        for want in [
            &["Jose", "JOSE", "José", "Josè", "Josê", "Josë"][..],
            &["Mueller", "muller", "Muller", "Müller", "MÜLLER"][..],
            &["Oster", "Öster", "Ostergaard", "Østergaard"][..],
            &["de Jong", "De jong", "De Jong", "De-Jong", "Dejong"][..],
            &["weiss", "Weiss", "WEISS", "Weisś", "Weiß"][..],
        ] {
            let mut got = want.to_vec();
            got.reverse();
            got.sort_by(|a, b| locale_cmp(a, b));
            assert_eq!(got, want);
        }
    }

    /// Every staff name of a scan in the order Node's `localeCompare` puts them (`SR_NAMES=<file>`:
    /// one name per line, sorted in Node). `cargo test --release -p scoutreporter-desktop
    /// locale_order_of_a_real_scan -- --ignored`
    #[test]
    #[ignore]
    fn locale_order_of_a_real_scan() {
        let text = std::fs::read_to_string(std::env::var("SR_NAMES").unwrap()).unwrap();
        let names: Vec<&str> = text.lines().collect();
        let wrong: Vec<_> = names.windows(2).filter(|w| locale_cmp(w[0], w[1]).is_gt()).collect();
        eprintln!("{} of {} pairs out of order: {:?}", wrong.len(), names.len(), &wrong[..wrong.len().min(20)]);
        assert!(wrong.is_empty());
    }

    #[test]
    fn search_ignores_case() {
        assert!(contains_lower("Jürgen KLOPP", "klopp"));
        assert!(contains_lower("Jürgen KLOPP", "jürgen"));
        assert!(!contains_lower("Pep", "klopp"));
        assert!(contains_lower("anything", ""));
    }
}
