//! Growth between two stored scans (port of packages/ui/desktop/GrowthClient.tsx): CA, PA and
//! attribute change per player, for every player in both scans. The comparison, filters, sorting
//! and paging run in the scan databases on a worker thread; typing is debounced (250 ms). As on
//! the website, the rows lie in the scrolling page, 100 more at a time ("Show more") up to 1000.

use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use iced::widget::{column, container, mouse_area, pick_list, rich_text, span, text, text_input};
use iced::{Alignment, Element, Length, Task, mouse};
use scoutreporter_core::desktop::bridge::{GrowthPage, GrowthQuery, ScanScope as InfoScope};
use scoutreporter_core::scan::growth::{GrowthSort, SortDir};
use scoutreporter_scan_db::SnapshotStore;

use crate::ctx::Ctx;
use crate::fonts;
use crate::i18n::{num, s};
use crate::screens::{Action, Request, Route};
use crate::theme;
use crate::widgets::button::{self, Size};
use crate::widgets::table::{self, Column, TableEvent, TableMsg, TableState, Width};
use crate::widgets::{self, notice, page, page_header, panel, rich};
use crate::work;

const PAGE: u32 = 100;
const MAX_ROWS: u32 = 1000;
const DEBOUNCE: Duration = Duration::from_millis(250);

/// A stored scan in the From and To lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanChoice {
    pub id: String,
    pub label: String,
}

impl fmt::Display for ScanChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

pub struct State {
    base_id: Option<String>,
    current_id: Option<String>,
    min_ca_gain: String,
    max_age: String,
    query: String,
    sort: GrowthSort,
    dir: SortDir,
    limit: u32,
    report: Option<Arc<GrowthPage>>,
    error: Option<String>,
    loading: bool,
    /// The query the report answers (or is being fetched for).
    asked: Option<(String, String, GrowthQuery)>,
    /// Bumped on every change while typing; a debounce fires only for the latest.
    typing: u64,
    /// Bumped per request; an older answer is dropped.
    request: u64,
    table: TableState,
    /// The row whose player name is under the mouse (underlined).
    hovered: Option<usize>,
}

impl Default for State {
    fn default() -> Self {
        State {
            base_id: None,
            current_id: None,
            min_ca_gain: String::new(),
            max_age: String::new(),
            query: String::new(),
            sort: GrowthSort::CaChange,
            dir: SortDir::Desc,
            limit: PAGE,
            report: None,
            error: None,
            loading: false,
            asked: None,
            typing: 0,
            request: 0,
            table: TableState::new(32.0).in_page(),
            hovered: None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Base(ScanChoice),
    Current(ScanChoice),
    MinCaGain(String),
    MaxAge(String),
    Query(String),
    Settled(u64),
    More,
    Answer(u64, Result<Arc<GrowthPage>, String>),
    Table(TableMsg),
    Go(Route),
    OpenPlayer(String),
    Hover(Option<usize>),
}

fn optional_number(v: &str) -> Option<f64> {
    let t = v.trim();
    if t.is_empty() { None } else { t.parse::<f64>().ok().filter(|n| n.is_finite()) }
}

/// Columns, in order; `Some(sort)` for the sortable ones.
fn columns(hide: bool) -> Vec<(&'static str, Option<GrowthSort>)> {
    let mut c = vec![("fm.terms.player", Some(GrowthSort::Name)), ("fm.terms.age", Some(GrowthSort::Age)), ("fm.terms.club", None)];
    if !hide {
        c.push(("desktop.growth.columns.ca", Some(GrowthSort::Ca)));
        c.push(("desktop.growth.columns.caChange", Some(GrowthSort::CaChange)));
        c.push(("desktop.growth.columns.paChange", Some(GrowthSort::PaChange)));
    }
    c.push(("fm.terms.attributes", Some(GrowthSort::AttributeChange)));
    c.push(("desktop.growth.columns.biggestChanges", None));
    c
}

impl State {
    /// The two scans compared: the chosen ones, else the newest against the one before it.
    fn pair(&self, ctx: &Ctx) -> Option<(String, String)> {
        let exists = |id: &Option<String>| id.as_ref().filter(|i| ctx.snapshots.iter().any(|s| &s.id == *i)).cloned();
        let current = exists(&self.current_id).or_else(|| ctx.snapshots.first().map(|s| s.id.clone()))?;
        let base = exists(&self.base_id).or_else(|| ctx.snapshots.iter().find(|s| s.id != current).map(|s| s.id.clone()))?;
        Some((base, current))
    }

    fn hide(ctx: &Ctx) -> bool {
        ctx.settings.hide_hidden
    }

    fn query(&self, ctx: &Ctx) -> GrowthQuery {
        let hide = Self::hide(ctx);
        let sort = if hide && matches!(self.sort, GrowthSort::CaChange | GrowthSort::PaChange | GrowthSort::Ca) { GrowthSort::AttributeChange } else { self.sort };
        GrowthQuery {
            min_ca_gain: if hide { None } else { optional_number(&self.min_ca_gain).map(|n| n.round().clamp(-200.0, 200.0) as i32) },
            max_age: optional_number(&self.max_age).map(|n| n.round().clamp(0.0, 100.0) as i32),
            query: Some(self.query.trim().chars().take(100).collect::<String>()).filter(|q| !q.is_empty()),
            sort,
            dir: self.dir,
            offset: Some(0),
            limit: self.limit,
        }
    }

    /// Ask for the report when what it depends on changed (on opening the screen, after scans
    /// were added or deleted, after a filter changed).
    pub fn refresh(&mut self, ctx: &Ctx) -> Task<Message> {
        // The header arrow follows the query's sort (the columns depend on hidden attributes).
        let q_sort = self.query(ctx).sort;
        self.table.sort = columns(Self::hide(ctx)).iter().position(|(_, s)| *s == Some(q_sort)).map(|c| (c, if self.dir == SortDir::Asc { table::SortDir::Asc } else { table::SortDir::Desc }));
        let Some((base, current)) = self.pair(ctx) else {
            self.report = None;
            self.asked = None;
            return Task::none();
        };
        if base == current {
            return Task::none();
        }
        let q = self.query(ctx);
        let asked = (base.clone(), current.clone(), q.clone());
        if self.asked.as_ref() == Some(&asked) && (self.report.is_some() || self.loading) {
            return Task::none();
        }
        self.asked = Some(asked);
        self.loading = true;
        self.error = None;
        self.request += 1;
        let req = self.request;
        let scans = ctx.paths.scans();
        let cache = ctx.growth.clone();
        work::blocking(move || {
            let store = SnapshotStore::new(scans);
            let run = || -> Result<GrowthPage, String> {
                let file = store.scan_file(&current).map_err(|e| e.to_string())?;
                let other = store.scan_file(&base).map_err(|e| e.to_string())?;
                let mut cache = cache.lock().map_err(|e| e.to_string())?;
                cache.compare(&file, &other, &q).map_err(|e| e.to_string())
            };
            Message::Answer(req, run().map(Arc::new))
        })
    }

    /// Debounce: query once typing has paused.
    fn settle(&mut self) -> Task<Message> {
        self.typing += 1;
        self.limit = PAGE;
        let t = self.typing;
        work::blocking(move || {
            std::thread::sleep(DEBOUNCE);
            Message::Settled(t)
        })
    }

    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        match msg {
            Message::Base(c) => {
                self.base_id = Some(c.id);
                self.limit = PAGE;
                self.refresh(ctx).into()
            }
            Message::Current(c) => {
                self.current_id = Some(c.id);
                self.limit = PAGE;
                self.refresh(ctx).into()
            }
            Message::MinCaGain(v) => {
                self.min_ca_gain = v;
                self.settle().into()
            }
            Message::MaxAge(v) => {
                self.max_age = v;
                self.settle().into()
            }
            Message::Query(v) => {
                self.query = v;
                self.settle().into()
            }
            Message::Settled(t) if t == self.typing => self.refresh(ctx).into(),
            Message::Settled(_) => Action::none(),
            Message::More => {
                self.limit = (self.limit + PAGE).min(MAX_ROWS);
                self.refresh(ctx).into()
            }
            Message::Answer(req, result) => {
                if req != self.request {
                    return Action::none();
                }
                self.loading = false;
                match result {
                    Ok(page) => {
                        let first_page = self.report.as_ref().is_none_or(|r| page.rows.len() <= r.rows.len());
                        self.report = Some(page);
                        if first_page {
                            return Action::task(self.table.reset());
                        }
                    }
                    Err(e) => self.error = Some(e),
                }
                Action::none()
            }
            Message::Table(m) => {
                let len = self.report.as_ref().map_or(0, |r| r.rows.len());
                let hide = Self::hide(ctx);
                let (task, event) = self.table.update(m, len);
                let mut action = Action::task(task.map(Message::Table));
                match event {
                    Some(TableEvent::Sort(col, d)) => {
                        if let Some((_, Some(sort))) = columns(hide).get(col) {
                            self.sort = *sort;
                            self.dir = if d == table::SortDir::Asc { SortDir::Asc } else { SortDir::Desc };
                            self.limit = PAGE;
                            action.task = Task::batch([action.task, self.refresh(ctx)]);
                        }
                    }
                    Some(TableEvent::Activate(i)) => {
                        if let Some(uid) = self.report.as_ref().and_then(|r| r.rows.get(i)).map(|r| r.player.uid.to_string())
                            && ctx.data.players.by_id(&uid).is_some()
                        {
                            action = action.and(Request::OpenPlayer(uid));
                        }
                    }
                    _ => {}
                }
                action
            }
            Message::Go(r) => Action::request(Request::Navigate(r)),
            Message::OpenPlayer(uid) => Action::request(Request::OpenPlayer(uid)),
            Message::Hover(row) => {
                self.hovered = row;
                Action::none()
            }
        }
    }

    /// A test command (feature `automation`): `more` (the "Show more" button), `query <text>`.
    pub fn automation(&self, cmd: &str) -> Option<Message> {
        let (verb, arg) = cmd.split_once(' ').unwrap_or((cmd, ""));
        Some(match verb {
            "more" => Message::More,
            "query" => Message::Query(arg.to_string()),
            _ => return None,
        })
    }

    /// Arrow keys move the selection in the table.
    pub fn nav(&mut self, nav: table::Nav) -> Task<Message> {
        let len = self.report.as_ref().map_or(0, |r| r.rows.len());
        let (task, _) = self.table.key(nav, len);
        task.map(Message::Table)
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let c = ctx.colors();
        let hide = Self::hide(ctx);
        let mut col = column![page_header(tr.t("desktop.growth.title"), Some(widgets::para_muted(tr.t("desktop.growth.intro"), dir).size(theme::TEXT).into()), None, dir)]
            .spacing(16)
            .width(Length::Fill);

        if ctx.snapshots.len() < 2 {
            let body = column![
                widgets::para(tr.t("desktop.growth.twoNeeded.title"), dir).font(fonts::SEMIBOLD),
                rich::muted(tr.parts("desktop.growth.twoNeeded.body", &[("count", num(ctx.snapshots.len() as f64))]), vec![("link", Message::Go(Route::Scans))], c, theme::SM, dir),
            ]
            .spacing(2);
            col = col.push(notice::notice_with(body.into(), dir));
            return page(col, 1280.0);
        }

        let choices: Vec<ScanChoice> = ctx
            .snapshots
            .iter()
            .map(|sn| ScanChoice { id: sn.id.clone(), label: tr.f("desktop.growth.option", &[("label", s(ctx.scan_label(sn))), ("count", num(sn.players as f64))]) })
            .collect();
        let (base, current) = self.pair(ctx).unwrap_or_default();
        let pick = |label: String, selected: &str, on: fn(ScanChoice) -> Message| -> Element<'a, Message> {
            let sel = choices.iter().find(|c| c.id == selected).cloned();
            column![
                widgets::strong(label),
                pick_list(choices.clone(), sel, on).text_size(theme::SM).padding([6, 8]).style(theme::select).menu_style(theme::menu),
            ]
            .spacing(4)
            .into()
        };
        let field = |label: String, value: &'a str, placeholder: String, on: fn(String) -> Message, width: Length, suffix: Option<String>| -> Element<'a, Message> {
            let input = text_input(&placeholder, value).on_input(on).size(theme::SM).padding([6, 8]).width(width).style(theme::field);
            let input: Element<'a, Message> = match suffix {
                Some(sfx) => dir.row([input.into(), widgets::small(sfx).into()]).spacing(6).align_y(Alignment::Center).into(),
                None => input.into(),
            };
            column![widgets::strong(label), input].spacing(4).into()
        };
        let mut filters: Vec<Element<'a, Message>> = vec![pick(tr.t("desktop.growth.from"), &base, Message::Base), pick(tr.t("desktop.growth.to"), &current, Message::Current)];
        if !hide {
            filters.push(field(tr.t("desktop.growth.gainedAtLeast"), &self.min_ca_gain, tr.t("desktop.growth.any"), Message::MinCaGain, Length::Fixed(80.0), Some(tr.t("desktop.growth.ca"))));
        }
        filters.push(field(tr.t("desktop.growth.maxAge"), &self.max_age, tr.t("desktop.growth.any"), Message::MaxAge, Length::Fixed(80.0), None));
        filters.push(container(field(tr.t("desktop.growth.search"), &self.query, tr.t("desktop.growth.searchPlaceholder"), Message::Query, Length::Fill, None)).width(Length::Fill).into());
        col = col.push(panel(dir.row(filters).spacing(16).align_y(Alignment::End)).padding([12, 16]));

        let scopes: Vec<Option<InfoScope>> = [&base, &current].iter().map(|id| ctx.snapshots.iter().find(|sn| &sn.id == *id).and_then(|sn| sn.scope)).collect();
        let club_scans = scopes.contains(&Some(InfoScope::Club));
        let scoped = club_scans || scopes.contains(&Some(InfoScope::Search));
        if scoped && base != current {
            let key = if club_scans { "desktop.growth.clubScans" } else { "desktop.growth.searchScans" };
            col = col.push(rich::muted(tr.parts(key, &[]), vec![("link", Message::Go(Route::Scans))], c, theme::SMALL, dir));
        }
        if base == current {
            col = col.push(notice::notice(tr.t("desktop.growth.sameScan.title"), tr.t("desktop.growth.sameScan.body"), dir));
        }
        if let Some(e) = &self.error {
            col = col.push(notice::notice(tr.t("desktop.growth.compareError"), e.clone(), dir));
        }
        if self.loading && self.report.is_none() {
            col = col.push(widgets::para_muted(tr.t("desktop.growth.comparing"), dir).size(theme::SM));
        }

        if let Some(report) = &self.report {
            let new_players = if report.new_players > 0 { if scoped { "search" } else { "full" } } else { "none" };
            let mut summary = tr.f(
                "desktop.growth.summary",
                &[
                    ("total", num(report.total as f64)),
                    ("hasDays", s(if report.days.is_some() { "yes" } else { "no" })),
                    ("days", num(report.days.unwrap_or(0) as f64)),
                    ("newPlayers", s(new_players)),
                    ("newCount", num(report.new_players as f64)),
                ],
            );
            if self.loading {
                summary.push(' ');
                summary.push_str(&tr.t("desktop.growth.updating"));
            }
            let mut section = column![container(widgets::para_muted(summary, dir)).padding([10, 16]), widgets::hr()];
            section = section.push(self.table(ctx, report));
            if report.total > report.rows.len() as u64 {
                let label = if self.limit >= MAX_ROWS {
                    tr.f("desktop.growth.firstOnly", &[("max", num(MAX_ROWS))])
                } else {
                    tr.f("desktop.growth.showMore", &[("count", num((PAGE as u64).min(report.total - report.rows.len() as u64) as f64))])
                };
                let more = button::outline(label, Size::Md).on_press_maybe((!self.loading && self.limit < MAX_ROWS).then_some(Message::More));
                section = section.push(widgets::hr()).push(container(more).padding([10, 16]).width(Length::Fill).align_x(dir.start()));
            }
            col = col.push(panel(section));
        }
        page(col, 1280.0)
    }

    fn table<'a>(&'a self, ctx: &'a Ctx, report: &'a GrowthPage) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let hide = Self::hide(ctx);
        let loaded: std::rc::Rc<HashSet<&str>> = std::rc::Rc::new(ctx.data.players.players.iter().map(|p| p.raw.unique_id.as_str()).collect());
        let (ink, hovered) = (ctx.colors().ink, self.hovered);
        let rows = &report.rows;
        let changed = |n: i32| -> fn(&iced::Theme) -> text::Style {
            match n.signum() {
                1 => theme::positive_text,
                -1 => theme::red_text,
                _ => theme::muted,
            }
        };
        let mut cols: Vec<Column<'a, Message>> = Vec::new();
        for (key, sort) in columns(hide) {
            let header = tr.t(key);
            let col = match key {
                "fm.terms.player" => {
                    let loaded = loaded.clone();
                    Column::new(header, Width::Fill(3)).ascending_first().cell(move |i| {
                    let r = &rows[i];
                    let uid = r.player.uid.to_string();
                    if loaded.contains(uid.as_str()) {
                        // Semibold body text, underlined on hover (PlayerLink with `hover:underline`).
                        let name = rich_text([span::<(), iced::Font>(r.player.name.clone()).font(fonts::SEMIBOLD).color(ink).underline(hovered == Some(i))]).size(theme::SM).wrapping(text::Wrapping::None);
                        mouse_area(name).interaction(mouse::Interaction::Pointer).on_enter(Message::Hover(Some(i))).on_exit(Message::Hover(None)).on_press(Message::OpenPlayer(uid)).into()
                    } else {
                        table::cell_strong(r.player.name.clone()).into()
                    }
                })
                }
                "fm.terms.age" => Column::new(header, Width::Px(64.0)).end().ascending_first().cell(move |i| table::cell_text(rows[i].player.age.map(|a| a.to_string()).unwrap_or_default()).into()),
                "fm.terms.club" => Column::new(header, Width::Fill(2)).cell(move |i| table::cell_text(rows[i].player.club.clone().unwrap_or_default()).style(theme::muted).into()),
                "desktop.growth.columns.ca" => Column::new(header, Width::Px(64.0)).end().cell(move |i| table::cell_text(rows[i].player.ca.to_string()).into()),
                "desktop.growth.columns.caChange" => Column::new(header, Width::Px(96.0)).end().cell(move |i| {
                    let n = rows[i].ca_change;
                    table::cell_strong(tr.signed(n as i64)).style(changed(n)).into()
                }),
                "desktop.growth.columns.paChange" => Column::new(header, Width::Px(96.0)).end().cell(move |i| {
                    let n = rows[i].pa_change;
                    table::cell_strong(tr.signed(n as i64)).style(changed(n)).into()
                }),
                "fm.terms.attributes" => Column::new(header, Width::Px(96.0)).end().cell(move |i| {
                    let n = rows[i].attribute_change;
                    table::cell_strong(tr.signed(n as i64)).style(changed(n)).into()
                }),
                _ => Column::new(header, Width::Fill(4)).cell(move |i| {
                    let text = rows[i].changes.iter().take(4).map(|ch| format!("{} {}", tr.attribute(ch.key), tr.signed(ch.delta() as i64))).collect::<Vec<_>>().join(", ");
                    table::cell_small(text).into()
                }),
            };
            cols.push(if sort.is_some() { col.sortable() } else { col });
        }
        table::view(&self.table, rows.len(), cols, Message::Table, ctx.dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_from_the_filter_fields() {
        assert_eq!(optional_number(" 5 "), Some(5.0));
        assert_eq!(optional_number(""), None);
        assert_eq!(optional_number("abc"), None);
        assert_eq!(columns(true).len(), 5);
        assert_eq!(columns(false).len(), 8);
    }
}
