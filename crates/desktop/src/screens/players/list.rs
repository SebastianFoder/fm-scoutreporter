//! The player list (AttributeModeHome.tsx and PlayerListClient.tsx): the source, the search from a
//! squad slot, the scoring basis, name search, criteria and saved filters, the sortable table with
//! paging (or "All", virtualised), selection for Compare, shortlist bookmarks, the shortlists, and
//! the player side panel.
//!
//! Speed: what each step depends on is cached separately ([`Cache`]): the index once per scan,
//! the scores once per scan and weight profile, the filtered and sorted rows per search, criteria
//! or sort. Rows are `u32` indices into the scan's players; nothing is cloned.

use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use iced::widget::{Id, button, checkbox, column, container, opaque, operation, pick_list, responsive, scrollable, space, stack, text, text_input};
use iced::{Alignment, Element, Length, Size, Task, Theme};
use scoutreporter_core::best_xi::formations::slot_label;
use scoutreporter_core::best_xi::money::currency_prefix;
use scoutreporter_core::best_xi::roles::{Role, resolve_role};
use scoutreporter_core::position_slots::PositionSlot;
use scoutreporter_core::scoring::{CompiledWeights, scale_score};
use scoutreporter_core::scouting::criteria::{ALL_SLOTS, PlayerCriteria, UnknownCostCounts};
use scoutreporter_core::scouting::dataset::{DatasetInfo, describe_dataset};
use scoutreporter_core::scouting::shortlists::{ScoutingStore, empty_store, parse_store};
use scoutreporter_core::url_params::UrlParams;
use scoutreporter_core::weights::BuiltIn;
use scoutreporter_core::{AttributeWeights, Player, WeightEmphasis, WeightProfile};

use super::criteria::{self, Outcome as CritOutcome};
use super::glyphs::{Glyph, glyph};
use super::model::{
    CONTEXT_PARAMS, DEFAULT_SORT, ListIndex, ListQuery, ListSort, PAGE_SIZES, PageSize, Scores, SortDir, SortKey, filter_rows, next_sort_from_click,
    search_tokens, sort_rows,
};
use super::profile::{self, Layout};
use super::shortlists::{self, Outcome as ListOutcome};
use super::{estimated_title, fee_cell, grade_title, pct, signed, source};
use crate::ctx::Ctx;
use crate::fonts;
use crate::i18n::{num, s};
use crate::icons::{self, Icon};
use crate::screens::settings::Tab;
use crate::screens::{Action, Request, Route};
use crate::store::keys;
use crate::theme::{self, alpha, colors};
use crate::widgets::button::{self as btn, Kind, Size as BSize};
use crate::widgets::grade::{self, StampSize};
use crate::widgets::table::{self, Column, Nav, TableEvent, TableMsg, TableState, Width};
use crate::widgets::{self, attribute, overlay, panel};

/// Row height of the table.
const ROW_H: f32 = 36.0;
/// Width of the player side panel (`max-w-[40rem]`).
const PANEL_W: f32 = 640.0;

/// The weights the list scores with: a squad slot's role, or the active profile (`useListScoring`).
#[derive(Clone, Debug)]
pub struct ListScoring {
    pub weights: AttributeWeights,
    pub emphasis: WeightEmphasis,
    pub name: String,
    pub from_search: bool,
}

/// The player now starting at the searched squad slot.
#[derive(Clone, Debug)]
pub struct Incumbent {
    pub id: String,
    pub name: String,
    /// Weighted average on the 1-20 scale, with the list's weights.
    pub avg: f64,
}

/// Everything the view and the keys need, derived from the scan, the settings and the list state.
pub struct Derived {
    pub index: Arc<ListIndex>,
    pub scores: Arc<Scores>,
    pub scoring: ListScoring,
    pub slot: Option<PositionSlot>,
    pub role: Option<Role>,
    pub incumbent: Option<Incumbent>,
    /// Filtered and sorted rows.
    pub sorted: Arc<Vec<u32>>,
    /// Rows before criteria and search (all, or all but your own players).
    pub base_len: usize,
    pub unknown: UnknownCostCounts,
    /// Your players in the list, and whether they can be hidden.
    pub mine: usize,
    pub can_hide_mine: bool,
    pub dataset: Arc<DatasetInfo>,
    pub currency: Arc<str>,
}

/// Per scan: generation, index, your players, dataset, currency.
type ScanCache = (u64, Arc<ListIndex>, Arc<Vec<bool>>, Arc<DatasetInfo>, Arc<str>);

#[derive(Default)]
struct Cache {
    scan: Option<ScanCache>,
    scores: Option<(ScoreKey, Arc<Scores>)>,
    rows: Option<(RowsKey, Arc<Derived>)>,
}

#[derive(Clone, PartialEq)]
struct ScoreKey {
    generation: u64,
    weights_rev: u64,
    role: Option<String>,
    slot: Option<String>,
}

#[derive(Clone, PartialEq)]
struct RowsKey {
    scores: ScoreKey,
    version: u64,
    show_mine: bool,
    highlights_rev: u64,
}

pub struct State {
    search: String,
    criteria: PlayerCriteria,
    sort: ListSort,
    page: usize,
    page_size: PageSize,
    /// slot, role, ref of a search from a squad slot.
    context: UrlParams,
    /// Ticked for Compare, in the order ticked.
    selected: Vec<String>,
    search_id: Id,
    table: TableState,
    /// The player in the side panel.
    panel: Option<String>,
    panel_potential: bool,
    panel_scroll: Id,
    crit: criteria::Ui,
    lists: shortlists::Ui,
    scouting: ScoutingStore,
    scouting_loaded: bool,
    /// Changed by the last scan load and not saved yet.
    scouting_dirty: bool,
    /// The "Go to" page typed.
    jump: Option<String>,
    generation: u64,
    /// Bumped by every change to what rows show (search, criteria, sort, context).
    version: u64,
    cache: RefCell<Cache>,
}

impl Default for State {
    fn default() -> Self {
        State {
            search: String::new(),
            criteria: PlayerCriteria::default(),
            sort: DEFAULT_SORT,
            page: 1,
            page_size: PageSize::Rows(10),
            context: UrlParams::new(),
            selected: Vec::new(),
            search_id: Id::unique(),
            table: TableState::new(ROW_H),
            panel: None,
            panel_potential: false,
            panel_scroll: Id::unique(),
            crit: criteria::Ui::default(),
            lists: shortlists::Ui::default(),
            scouting: empty_store(),
            scouting_loaded: false,
            scouting_dirty: false,
            jump: None,
            generation: u64::MAX,
            version: 0,
            cache: RefCell::new(Cache::default()),
        }
    }
}

/// A page size in the Rows select.
#[derive(Clone, Debug, PartialEq)]
pub struct SizeChoice {
    size: PageSize,
    label: String,
}

impl std::fmt::Display for SizeChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Search(String),
    ClearSearch,
    Table(TableMsg),
    Toggle(String),
    ShowMine(bool),
    Criteria(criteria::Message),
    Shortlist(shortlists::Message),
    Bookmark(u32),
    Page(usize),
    PageSize(SizeChoice),
    Jump(String),
    JumpGo,
    ClosePanel,
    PanelPotential(bool),
    /// The side panel's "Full page" (handled by the Players screen).
    Open(String),
    /// Compare with this query (handled by the Players screen).
    CompareIds(String),
    CompareSelected,
    Request(Request),
}

/// A search's squad slot and role (`useSearchContext`), and the weights it scores with
/// (`useListScoring`): the role when the search carries one, else the active profile.
pub fn search_scoring(ctx: &Ctx, context: &UrlParams) -> (Option<PositionSlot>, Option<Role>, ListScoring) {
    let slot = context.get("slot").and_then(|s| ALL_SLOTS.iter().copied().find(|x| x.as_str() == s));
    let profiles = ctx.weight_profiles();
    let role = context.get("role").filter(|r| !r.is_empty()).and_then(|r| {
        let saved = profiles.iter().any(|p| p.id == r);
        (saved || slot.is_some()).then(|| resolve_role(slot.unwrap_or(PositionSlot::ST), r, profiles))
    });
    let scoring = match &role {
        Some(r) => {
            let as_profile = WeightProfile { id: r.id.clone(), name: r.name.clone(), built_in: Some(BuiltIn::Fm27), ..Default::default() };
            ListScoring {
                weights: r.weights.clone(),
                emphasis: if r.emphasis == WeightEmphasis::Squared { WeightEmphasis::Squared } else { WeightEmphasis::Linear },
                name: ctx.profile_name(&as_profile),
                from_search: true,
            }
        }
        None => {
            let a = ctx.active_weights();
            ListScoring { weights: a.profile.weights.clone(), emphasis: a.emphasis, name: ctx.profile_name(&a.profile), from_search: false }
        }
    };
    (slot, role, scoring)
}

fn now_iso() -> String {
    scoutreporter_reader::date::DateTime::utc_now().iso_utc()
}

fn timing_log() -> bool {
    cfg!(feature = "automation") || std::env::var_os("SR_TIMING").is_some()
}

impl State {
    fn bump(&mut self) {
        self.version += 1;
        self.page = 1;
    }

    fn show_mine(ctx: &Ctx) -> bool {
        // useStoredToggle: "1" or "0", on by default.
        ctx.store.get(keys::PLAYERS_SHOW_MY_CLUB) != Some("0")
    }

    fn ensure_scouting(&mut self, ctx: &Ctx) {
        if !self.scouting_loaded {
            self.scouting_loaded = true;
            self.scouting = ctx.store.get(keys::SCOUTING).and_then(|r| serde_json::from_str(r).ok()).map(|v| parse_store(&v)).unwrap_or_else(empty_store);
        }
    }

    fn save_scouting(&self, ctx: &mut Ctx) {
        ctx.store.set_json(keys::SCOUTING, &self.scouting);
    }

    fn scoring(&self, ctx: &Ctx) -> (Option<PositionSlot>, Option<Role>, ListScoring) {
        search_scoring(ctx, &self.context)
    }

    /// Everything derived, recomputed only where its inputs changed.
    pub fn derived(&self, ctx: &Ctx) -> Arc<Derived> {
        let players = &ctx.data.players.players;
        let gen_ = ctx.data.generation;
        let mut cache = self.cache.borrow_mut();
        let started = Instant::now();
        let mut log: Vec<String> = Vec::new();

        if cache.scan.as_ref().is_none_or(|s| s.0 != gen_) {
            let t = Instant::now();
            let index = Arc::new(ListIndex::new(players));
            // Your players: the squad import plus the loans out (AttributeModeHome's mineIds).
            let mut mine: HashSet<&str> = ctx.data.squad.as_ref().map(|s| s.players.iter().map(|p| p.raw.unique_id.as_str()).collect()).unwrap_or_default();
            if let Some(l) = &ctx.data.players.source.loaned_out {
                mine.extend(l.iter().map(String::as_str));
            }
            let flags: Vec<bool> = players.iter().map(|p| mine.contains(p.raw.unique_id.as_str())).collect();
            let dataset = describe_dataset(players.len() as u64, Some(&ctx.data.players.source), None);
            let currency: Arc<str> = players
                .iter()
                .find_map(|p| currency_prefix(p.raw.transfer_value_range.as_deref()).or_else(|| currency_prefix(p.raw.wage.as_deref())))
                .unwrap_or("€")
                .into();
            cache.scan = Some((gen_, index, Arc::new(flags), Arc::new(dataset), currency));
            cache.scores = None;
            cache.rows = None;
            log.push(format!("index {:.1} ms", t.elapsed().as_secs_f64() * 1000.0));
        }
        let (_, index, mine_flags, dataset, currency) = cache.scan.clone().expect("set above");

        let score_key = ScoreKey {
            generation: gen_,
            weights_rev: ctx.prefs.weights_rev,
            role: self.context.get("role").map(str::to_string),
            slot: self.context.get("slot").map(str::to_string),
        };
        let (slot, role, scoring) = self.scoring(ctx);
        if cache.scores.as_ref().is_none_or(|s| s.0 != score_key) {
            let t = Instant::now();
            let scores = Arc::new(Scores::new(players, &CompiledWeights::new(&scoring.weights, scoring.emphasis)));
            cache.scores = Some((score_key.clone(), scores));
            log.push(format!("scores {:.1} ms", t.elapsed().as_secs_f64() * 1000.0));
        }
        let scores = cache.scores.as_ref().expect("set above").1.clone();

        let show_mine = Self::show_mine(ctx);
        let rows_key = RowsKey { scores: score_key, version: self.version, show_mine, highlights_rev: ctx.prefs.highlights_rev };
        if let Some((k, d)) = &cache.rows
            && *k == rows_key
        {
            return d.clone();
        }
        let t = Instant::now();
        let mine = mine_flags.iter().filter(|&&m| m).count();
        let can_hide_mine = mine > 0 && ctx.data.players.source.club_only != Some(true);
        let hide = !show_mine && can_hide_mine;
        let base: Vec<u32> = (0..players.len() as u32).filter(|&i| !hide || !mine_flags[i as usize]).collect();
        let unknown = index.unknown_costs(&base);
        let tokens = search_tokens(self.search.trim());
        let mut rows = filter_rows(&index, players, &base, &self.criteria, &tokens);
        let filtered_ms = t.elapsed().as_secs_f64() * 1000.0;
        let t = Instant::now();
        sort_rows(&mut rows, self.effective_sort(ctx), players, &index, &scores);
        log.push(format!("filter {filtered_ms:.1} ms, sort {:.1} ms ({} rows)", t.elapsed().as_secs_f64() * 1000.0, rows.len()));

        let incumbent = self.context.get("ref").filter(|r| !r.is_empty()).and_then(|id| {
            let p = ctx.data.squad.as_ref().and_then(|s| s.by_id(id)).or_else(|| index.find(id).map(|i| &players[i]))?;
            let w = CompiledWeights::new(&scoring.weights, scoring.emphasis);
            Some(Incumbent { id: p.raw.unique_id.clone(), name: p.raw.player.clone(), avg: w.average(&p.raw.attrs) })
        });
        let d = Arc::new(Derived {
            index,
            scores,
            scoring,
            slot,
            role,
            incumbent,
            sorted: Arc::new(rows),
            base_len: base.len(),
            unknown,
            mine,
            can_hide_mine,
            dataset,
            currency,
        });
        cache.rows = Some((rows_key, d.clone()));
        if timing_log() {
            eprintln!("[timing] players list: {} (total {:.1} ms)", log.join(", "), started.elapsed().as_secs_f64() * 1000.0);
        }
        d
    }

    /// The sort, with an attribute column only while it is shown.
    fn effective_sort(&self, ctx: &Ctx) -> ListSort {
        match self.sort.key {
            SortKey::Attr(k) if !ctx.highlighted().contains(&k) => DEFAULT_SORT,
            _ => self.sort,
        }
    }

    /// The table's columns, by sort key (None: not sortable).
    fn column_keys(&self, ctx: &Ctx, d: &Derived) -> Vec<Option<SortKey>> {
        let mut keys = vec![None, Some(SortKey::Player), Some(SortKey::Position), Some(SortKey::Age), Some(SortKey::Score), Some(SortKey::VsAge)];
        if d.scores.has_potential {
            keys.push(Some(SortKey::Potential));
        }
        if d.incumbent.is_some() {
            keys.push(Some(SortKey::Delta));
        }
        keys.push(Some(SortKey::Value));
        keys.push(Some(SortKey::Wage));
        keys.extend(ctx.highlighted().iter().map(|&k| Some(SortKey::Attr(k))));
        keys.push(None);
        keys
    }

    /// The list is shown again: put the sort arrow where the columns are now.
    pub fn shown(&mut self, ctx: &Ctx) {
        self.sync_sort(ctx);
    }

    /// Put the table's sort arrow on the sorted column.
    fn sync_sort(&mut self, ctx: &Ctx) {
        let d = self.derived(ctx);
        let sort = self.effective_sort(ctx);
        let keys = self.column_keys(ctx, &d);
        self.table.sort = keys.iter().position(|k| *k == Some(sort.key)).map(|i| (i, if sort.dir == SortDir::Asc { table::SortDir::Asc } else { table::SortDir::Desc }));
    }

    /// The page's rows: [from, to) in `sorted`.
    fn page_range(&self, total: usize) -> (usize, usize, usize) {
        match self.page_size {
            PageSize::All => (0, total, 1),
            PageSize::Rows(size) => {
                let count = total.div_ceil(size).max(1);
                let page = self.page.clamp(1, count);
                let from = ((page - 1) * size).min(total);
                (from, (from + size).min(total), count)
            }
        }
    }

    /// The players in the page, in order.
    fn page_rows(&self, d: &Derived) -> Vec<u32> {
        let (from, to, _) = self.page_range(d.sorted.len());
        d.sorted[from..to].to_vec()
    }

    pub fn datasets_changed(&mut self, ctx: &Ctx) -> Task<Message> {
        self.generation = ctx.data.generation;
        self.panel = None;
        self.page = 1;
        self.ensure_scouting(ctx);
        // Keep shortlist entries of this career up to date with the scan (refreshSeen).
        let d = self.derived(ctx);
        if !ctx.data.players.is_empty() {
            let players = &ctx.data.players.players;
            let seen = d.dataset.taken_at.clone().filter(|t| !t.is_empty()).unwrap_or_else(now_iso);
            if self.scouting.refresh_seen(&d.dataset.scope, |id| d.index.find(id).map(|i| &players[i].raw), &seen) {
                // Saved with the next update (this has no write access to the store).
                self.scouting_dirty = true;
            }
        }
        self.sync_sort(ctx);
        self.table.reset()
    }

    /// Show the list for a web-app list query (a saved filter, or Squad's "Find targets").
    pub fn apply_query(&mut self, query: &str, ctx: &Ctx) -> Task<Message> {
        let q = ListQuery::parse(query, ctx.highlighted());
        self.criteria = q.criteria;
        self.search = q.q;
        self.page_size = q.page_size;
        self.sort = q.sort;
        self.context = q.context;
        self.crit = criteria::Ui::default();
        self.bump();
        self.sync_sort(ctx);
        self.table.reset()
    }

    fn list_query(&self) -> ListQuery {
        ListQuery { criteria: self.criteria.clone(), q: self.search.trim().to_string(), page_size: self.page_size, sort: self.sort, context: self.context.clone() }
    }

    fn compare_query(&self, ids: &[String]) -> String {
        let mut p = self.context.clone();
        p.set("ids", &ids.join(","));
        p.to_string()
    }

    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        self.ensure_scouting(ctx);
        if std::mem::take(&mut self.scouting_dirty) {
            self.save_scouting(ctx);
        }
        let action = match msg {
            Message::Search(q) => {
                self.search = q;
                self.bump();
                Action::task(self.table.reset())
            }
            Message::ClearSearch => {
                self.search.clear();
                self.bump();
                Action::task(self.table.reset())
            }
            Message::Table(m) => {
                let d = self.derived(ctx);
                let rows = self.page_rows(&d);
                let (task, event) = self.table.update(m, rows.len());
                let keys = self.column_keys(ctx, &d);
                let mut out = Action::task(task.map(Message::Table));
                match event {
                    Some(TableEvent::Sort(col, _)) => {
                        if let Some(Some(key)) = keys.get(col) {
                            self.sort = next_sort_from_click(*key, self.effective_sort(ctx));
                            self.bump();
                            out = Action::task(self.table.reset());
                        }
                    }
                    Some(TableEvent::Activate(i)) => {
                        if let Some(&r) = rows.get(i) {
                            self.open_panel(ctx.data.players.players[r as usize].raw.unique_id.clone());
                            out = Action::task(Task::batch([out.task, operation::scroll_to(self.panel_scroll.clone(), operation::AbsoluteOffset { x: None, y: Some(0.0) })]));
                        }
                    }
                    _ => {}
                }
                out
            }
            Message::Toggle(id) => {
                match self.selected.iter().position(|x| *x == id) {
                    Some(i) => {
                        self.selected.remove(i);
                    }
                    None => self.selected.push(id),
                }
                Action::none()
            }
            Message::ShowMine(on) => {
                ctx.store.set(keys::PLAYERS_SHOW_MY_CLUB, if on { "1" } else { "0" });
                self.page = 1;
                Action::task(self.table.reset())
            }
            Message::Criteria(m) => {
                let out = self.crit.update(m, &self.criteria);
                match out {
                    CritOutcome::None => Action::none(),
                    CritOutcome::Criteria(c) => {
                        self.criteria = c;
                        self.bump();
                        Action::task(self.table.reset())
                    }
                    CritOutcome::ClearAll => {
                        self.criteria = PlayerCriteria::default();
                        self.search.clear();
                        for k in CONTEXT_PARAMS {
                            self.context.delete(k);
                        }
                        self.bump();
                        Action::task(self.table.reset())
                    }
                    CritOutcome::ClearSearch => {
                        self.search.clear();
                        self.bump();
                        Action::task(self.table.reset())
                    }
                    CritOutcome::ClearContext => {
                        for k in CONTEXT_PARAMS {
                            self.context.delete(k);
                        }
                        self.bump();
                        Action::task(self.table.reset())
                    }
                    CritOutcome::SaveView(name) => {
                        self.scouting.save_view(&name, &self.list_query().to_query(), &now_iso());
                        self.save_scouting(ctx);
                        Action::none()
                    }
                    CritOutcome::DeleteView(id) => {
                        self.scouting.delete_view(&id);
                        self.save_scouting(ctx);
                        Action::none()
                    }
                    CritOutcome::ApplyView(q) => Action::task(self.apply_query(&q, ctx)),
                }
            }
            Message::Shortlist(m) => {
                let d = self.derived(ctx);
                let default_name = self.default_list_name(ctx, &d);
                let ref_id = self.context.get("ref").filter(|r| !r.is_empty()).map(str::to_string);
                let players = &ctx.data.players.players;
                let index = d.index.clone();
                let out = self.lists.update(m, &mut self.scouting, &d.dataset, &default_name, ref_id.as_deref(), &now_iso(), |id| index.find(id).is_some());
                let _ = players;
                match out {
                    ListOutcome::None => Action::none(),
                    ListOutcome::Changed => {
                        self.save_scouting(ctx);
                        Action::none()
                    }
                    ListOutcome::Compare(ids) => {
                        let q = self.compare_query(&ids);
                        self.save_scouting(ctx);
                        Action::task(Task::done(Message::CompareIds(q)))
                    }
                    ListOutcome::Open(id) => {
                        self.open_panel(id);
                        Action::none()
                    }
                    ListOutcome::TrySquad(id) => Action::request(Request::TryInSquad(id)),
                }
            }
            Message::Bookmark(i) => {
                let d = self.derived(ctx);
                let default_name = self.default_list_name(ctx, &d);
                let Some(p) = ctx.data.players.players.get(i as usize) else { return Action::none() };
                let now = now_iso();
                let seen = d.dataset.taken_at.clone().filter(|t| !t.is_empty()).unwrap_or_else(|| now.clone());
                let scope = d.dataset.scope.clone();
                let list_id = match self.scouting.active_shortlist(&scope) {
                    Some(l) => l.id.clone(),
                    None => self.scouting.create_shortlist(&default_name, &scope, &d.dataset.scope_label, &now).id,
                };
                let on = self.scouting.shortlists.iter().find(|l| l.id == list_id).is_some_and(|l| l.entries.iter().any(|e| e.id == p.raw.unique_id));
                if on {
                    self.scouting.remove_from_shortlist(&list_id, &p.raw.unique_id);
                } else {
                    self.scouting.add_to_shortlist(&list_id, &p.raw, &seen, &now);
                }
                self.save_scouting(ctx);
                Action::none()
            }
            Message::Page(p) => {
                self.page = p.max(1);
                self.jump = None;
                Action::task(self.table.reset())
            }
            Message::PageSize(c) => {
                self.page_size = c.size;
                self.page = 1;
                self.jump = None;
                Action::task(self.table.reset())
            }
            Message::Jump(v) => {
                self.jump = Some(v);
                Action::none()
            }
            Message::JumpGo => {
                let d = self.derived(ctx);
                let (_, _, count) = self.page_range(d.sorted.len());
                if let Some(n) = self.jump.take().and_then(|v| v.trim().parse::<i64>().ok()) {
                    self.page = n.clamp(1, count as i64) as usize;
                }
                Action::task(self.table.reset())
            }
            Message::ClosePanel => {
                self.panel = None;
                Action::none()
            }
            Message::PanelPotential(on) => {
                self.panel_potential = on;
                Action::none()
            }
            Message::Open(_) | Message::CompareIds(_) => Action::none(),
            Message::CompareSelected => {
                let d = self.derived(ctx);
                let ids = match &d.incumbent {
                    Some(inc) if !self.selected.contains(&inc.id) => std::iter::once(inc.id.clone()).chain(self.selected.iter().cloned()).collect(),
                    _ => self.selected.clone(),
                };
                if ids.len() < 2 {
                    return Action::none();
                }
                Action::task(Task::done(Message::CompareIds(self.compare_query(&ids))))
            }
            Message::Request(r) => Action::request(r),
        };
        self.sync_sort(ctx);
        action
    }

    fn open_panel(&mut self, id: String) {
        if self.panel.as_deref() != Some(id.as_str()) {
            self.panel_potential = false;
        }
        self.panel = Some(id);
    }

    fn default_list_name(&self, ctx: &Ctx, d: &Derived) -> String {
        match d.slot {
            Some(slot) => ctx.tr.f("scouting.shortlist.slotTargets", &[("slot", s(slot_label(slot)))]),
            None => ctx.tr.t("scouting.shortlist.defaultName"),
        }
    }

    pub fn key(&mut self, key: &iced::keyboard::Key, ctx: &Ctx) -> Task<Message> {
        use iced::keyboard::{Key, key::Named};
        if let Key::Named(Named::Escape) = key {
            if self.crit.open.is_some() {
                self.crit.open = None;
            } else {
                self.panel = None;
            }
            return Task::none();
        }
        let d = self.derived(ctx);
        let rows = self.page_rows(&d);
        if let Key::Named(Named::Space) = key {
            if let Some(&r) = self.table.selected.and_then(|i| rows.get(i)) {
                let id = ctx.data.players.players[r as usize].raw.unique_id.clone();
                match self.selected.iter().position(|x| *x == id) {
                    Some(i) => {
                        self.selected.remove(i);
                    }
                    None => self.selected.push(id),
                }
            }
            return Task::none();
        }
        let Some(nav) = Nav::from_key(key) else { return Task::none() };
        let (task, event) = self.table.key(nav, rows.len());
        let id_at = |i: usize| rows.get(i).map(|&r| ctx.data.players.players[r as usize].raw.unique_id.clone());
        match event {
            Some(TableEvent::Activate(i)) => {
                if let Some(id) = id_at(i) {
                    self.open_panel(id);
                }
            }
            Some(TableEvent::Select(i)) if self.panel.is_some() => {
                if let Some(id) = id_at(i) {
                    self.open_panel(id);
                }
            }
            _ => {}
        }
        task.map(Message::Table)
    }

    /// Focus the search field (Ctrl+F).
    pub fn focus_search(&self) -> Task<Message> {
        operation::focus(self.search_id.clone())
    }

    // ---------- view ----------

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let best_xi = btn::outline(format!("{} {}", tr.t("fm.terms.bestXi"), dir.forward()), BSize::Md).on_press(Message::Request(Request::Navigate(Route::BestXi)));
        let header = widgets::page_header(tr.t("fm.terms.players"), Some(widgets::para_muted(tr.t("players.home.intro"), dir).size(theme::TEXT).into()), Some(best_xi.into()), dir);

        if ctx.data.players.is_empty() {
            let empty = widgets::rich::muted(tr.parts("players.home.emptyDesktop", &[]), vec![], ctx.colors(), theme::SM, dir);
            return widgets::page(column![header, panel(empty).padding([24, 16])].spacing(16), 1280.0);
        }

        let screen: Element<'a, Message> = responsive(move |size| self.content(ctx, size)).into();
        let screen = match self.panel.as_deref().and_then(|id| super::find_player(ctx, id)) {
            Some(p) => {
                let body = profile::view_player(ctx, p, Layout::Panel, self.panel_potential, Message::PanelPotential, |u| Message::Request(Request::OpenUrl(u)));
                let side = column![
                    profile::panel_bar(ctx, Message::Open(p.raw.unique_id.clone()), Message::ClosePanel),
                    scrollable(container(body).padding(16)).id(self.panel_scroll.clone()).style(theme::scrollbars).height(Length::Fill),
                ];
                let side = container(side).width(PANEL_W).height(Length::Fill).style(theme::side_panel);
                // Not modal: the table behind stays clickable.
                stack![screen, dir.row([space().width(Length::Fill).into(), opaque(side)]).height(Length::Fill)].into()
            }
            None => screen,
        };
        if self.lists.confirm_delete {
            let d = self.derived(ctx);
            let list = self.scouting.active_shortlist(&d.dataset.scope);
            let (name, count) = list.map(|l| (l.name.clone(), l.entries.len())).unwrap_or_default();
            let dialog = column![
                widgets::para(tr.f("scouting.shortlist.confirmDelete", &[("name", s(name)), ("count", num(count as f64))]), dir),
                btn::group(
                    vec![
                        btn::button(tr.t("common.delete"), Kind::Red, BSize::Md).on_press(Message::Shortlist(shortlists::Message::ConfirmDelete)).into(),
                        btn::outline(tr.t("common.cancel"), BSize::Md).on_press(Message::Shortlist(shortlists::Message::CancelDelete)).into(),
                    ],
                    dir
                ),
            ]
            .spacing(16);
            return overlay::modal(screen, dialog, Message::Shortlist(shortlists::Message::CancelDelete), 420.0);
        }
        screen
    }

    fn content<'a>(&'a self, ctx: &'a Ctx, size: Size) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let d = self.derived(ctx);
        let best_xi = btn::outline(format!("{} {}", tr.t("fm.terms.bestXi"), dir.forward()), BSize::Md).on_press(Message::Request(Request::Navigate(Route::BestXi)));
        let header = widgets::page_header(tr.t("fm.terms.players"), Some(widgets::para_muted(tr.t("players.home.intro"), dir).size(theme::TEXT).into()), Some(best_xi.into()), dir);
        let mut parts: Vec<Element<'a, Message>> = vec![header, source::view(ctx, &d.dataset, Message::Request(Request::Navigate(Route::Scans)))];
        if let Some(c) = self.context_section(ctx, &d) {
            parts.push(c);
        }
        let inner_w = (size.width - 40.0).min(1280.0) - 2.0;
        parts.push(self.list_panel(ctx, &d, inner_w, size.height));
        let lookup_index = d.index.clone();
        let players: &'a [Player] = &ctx.data.players.players;
        let squad = ctx.data.squad.clone();
        let has_squad = squad.as_ref().is_some_and(|s| !s.is_empty());
        let squad_ids: HashSet<String> = squad.map(|s| s.players.iter().map(|p| p.raw.unique_id.clone()).collect()).unwrap_or_default();
        let lists = shortlists::view(
            ctx,
            &self.lists,
            &self.scouting,
            &d.dataset,
            self.context.get("ref").is_some_and(|r| !r.is_empty()),
            move |id| lookup_index.find(id).map(|i| &players[i]),
            move |id| squad_ids.contains(id),
            has_squad,
        )
        .map(Message::Shortlist);
        parts.push(lists);
        widgets::page(column(parts).spacing(16), 1280.0)
    }

    /// "Finding targets for D (C) · Scored as ... · Starter ..." (a search from a squad slot).
    fn context_section<'a>(&'a self, ctx: &'a Ctx, d: &Derived) -> Option<Element<'a, Message>> {
        let has_ref = self.context.get("ref").is_some_and(|r| !r.is_empty());
        if d.slot.is_none() && d.role.is_none() && !has_ref {
            return None;
        }
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let finding = match d.slot {
            Some(slot) => tr.f("scouting.context.findingFor", &[("slot", s(slot_label(slot)))]),
            None => tr.t("scouting.context.finding"),
        };
        let dot = || -> Element<'a, Message> { widgets::small("·").into() };
        let mut items: Vec<Element<'a, Message>> = vec![
            glyph(Glyph::Target, 16.0).style(|t: &Theme, _| iced::widget::svg::Style { color: Some(colors(t).series1) }).into(),
            text(finding).size(theme::SM).font(fonts::SEMIBOLD).into(),
            dot(),
            text(tr.f("scouting.context.scoredAs", &[("role", s(d.scoring.name.clone()))])).size(theme::SM).into(),
        ];
        if has_ref {
            items.push(dot());
            match &d.incumbent {
                Some(inc) => items.push(
                    container(widgets::rich::view(
                        tr.parts("scouting.context.starter", &[("name", s(inc.name.clone())), ("score", s(tr.fixed(inc.avg, 1)))]),
                        vec![],
                        ctx.colors(),
                        theme::SM,
                        dir,
                    ))
                    .width(Length::Shrink)
                    .into(),
                ),
                None => items.push(widgets::small(tr.t("scouting.context.starterMissing")).size(theme::SM).into()),
            }
        }
        let back_icon: Element<'a, Message> = glyph(if dir.rtl { Glyph::ArrowRight } else { Glyph::ArrowLeft }, 14.0).into();
        let back = button(container(dir.row([back_icon, text(tr.t("scouting.context.backToSquad")).size(theme::SMALL).into()]).spacing(4).align_y(Alignment::Center)).center_y(Length::Fill))
            .height(32)
            .padding([0, 12])
            .style(theme::button_outline)
            .on_press(Message::Request(Request::Navigate(Route::Squad)));
        let r = dir.row([container(super::fm27::wrap_row(items, dir)).width(Length::Fill).into(), back.into()]).spacing(12).align_y(Alignment::Center);
        Some(
            container(r)
                .padding([12, 16])
                .width(Length::Fill)
                .style(|t: &Theme| {
                    let c = colors(t);
                    container::Style {
                        background: Some(theme::mix(c.surface, c.series1, 0.06).into()),
                        border: iced::Border { color: alpha(c.series1, 0.5), width: 1.0, radius: theme::RADIUS.into() },
                        text_color: Some(c.ink),
                        ..Default::default()
                    }
                })
                .into(),
        )
    }

    fn list_panel<'a>(&'a self, ctx: &'a Ctx, d: &Arc<Derived>, inner_w: f32, view_h: f32) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;

        // Basis, selection, show my players, buttons.
        let link = if d.scoring.from_search { None } else { Some(("link", Message::Request(Request::OpenSettings(Tab::Weights)))) };
        let mut parts = tr.parts("scouting.list.basis", &[("profile", s(d.scoring.name.clone()))]);
        if !self.selected.is_empty() {
            parts.push(scoutreporter_i18n::Part::Text(" · ".into()));
            parts.push(scoutreporter_i18n::Part::Tag("b".into(), vec![scoutreporter_i18n::Part::Text(tr.f("players.selectedCount", &[("count", num(self.selected.len() as f64))]))]));
        }
        let basis = column![
            widgets::rich::view(parts, link.into_iter().collect(), ctx.colors(), theme::SM, dir),
            widgets::para_muted(tr.t("scouting.list.scale"), dir),
        ]
        .spacing(2)
        .width(Length::Fill);
        let mut top: Vec<Element<'a, Message>> = vec![basis.into()];
        if d.can_hide_mine {
            let cb = checkbox(Self::show_mine(ctx)).size(16).style(theme::check).on_toggle(Message::ShowMine);
            let label = text(tr.f("players.home.showMyPlayers", &[("count", num(d.mine as f64))])).size(theme::SM).wrapping(text::Wrapping::None);
            let item = dir.row([cb.into(), label.into()]).spacing(8).align_y(Alignment::Center);
            top.push(iced::widget::tooltip(item, container(widgets::small(tr.t("players.home.myPlayersTitle"))).padding([4, 8]).style(theme::floating), iced::widget::tooltip::Position::Bottom).into());
        }
        let icon_button = |g: Glyph, label: String, primary: bool, msg: Option<Message>| -> Element<'a, Message> {
            let i: Element<'a, Message> = glyph(g, 16.0).style(if primary { icons::on_accent } else { icons::ink }).into();
            let content = dir.row([i, text(label).size(theme::SM).font(fonts::SEMIBOLD).into()]).spacing(6).align_y(Alignment::Center);
            button(container(content).center_y(Length::Fill))
                .height(36)
                .padding([0, 14])
                .style(if primary { theme::button_primary } else { theme::button_outline })
                .on_press_maybe(msg)
                .into()
        };
        let need = if d.incumbent.is_some() { 1 } else { 2 };
        let compare_label = if d.incumbent.is_some() {
            tr.f("scouting.list.compareWithStarter", &[("count", num(self.selected.len() as f64))])
        } else {
            tr.f("players.home.compareSelected", &[("count", num(self.selected.len() as f64))])
        };
        top.push(
            btn::group(
                vec![
                    icon_button(Glyph::Sliders, tr.t("players.home.weights"), false, Some(Message::Request(Request::OpenSettings(Tab::Weights)))),
                    icon_button(Glyph::Columns, tr.t("players.home.columns"), false, Some(Message::Request(Request::OpenSettings(Tab::Columns)))),
                    icon_button(Glyph::Compare, compare_label, true, (self.selected.len() >= need).then_some(Message::CompareSelected)),
                ],
                dir,
            ),
        );
        let top = container(dir.row(top).spacing(20).align_y(Alignment::Center)).padding([12, 16]);

        // Title and search.
        let search_icon: Element<'a, Message> = glyph(Glyph::Search, 16.0).style(icons::muted).into();
        let input = text_input(&tr.t("players.list.searchPlaceholder"), &self.search).id(self.search_id.clone()).on_input(Message::Search).size(theme::SM).padding([7, 8]).style(theme::field);
        let input = if dir.rtl { input.align_x(iced::alignment::Horizontal::Right) } else { input };
        let mut search_row = vec![search_icon, input.into()];
        if !self.search.is_empty() {
            search_row.push(btn::icon(Icon::X, Kind::Icon, BSize::Sm).on_press(Message::ClearSearch).into());
        }
        let search = container(dir.row(search_row).spacing(6).align_y(Alignment::Center)).width(384);
        let title_row = dir
            .row([widgets::section_title(tr.t("fm.terms.players")).width(Length::Fill).align_x(dir.text_start()).into(), search.into()])
            .spacing(12)
            .align_y(Alignment::Center);

        // Criteria.
        let context_chip = (d.role.is_some() || self.context.get("ref").is_some_and(|r| !r.is_empty())).then(|| tr.f("scouting.context.chip", &[("role", s(d.scoring.name.clone()))]));
        let bar = criteria::view(
            ctx,
            &self.crit,
            &self.criteria,
            &d.currency,
            (d.unknown.fee, d.unknown.wage),
            d.sorted.len(),
            d.base_len,
            source::scope_note(ctx, &d.dataset),
            &self.scouting.views,
            self.search.trim(),
            context_chip,
        )
        .map(Message::Criteria);

        let mut col: Vec<Element<'a, Message>> = vec![top.into(), widgets::hr().into(), container(column![title_row, bar].spacing(12)).padding([12, 16]).into()];
        if d.sorted.is_empty() {
            col.push(container(widgets::para_muted(tr.t("scouting.list.noMatch"), dir).size(theme::SM)).padding(iced::Padding { top: 0.0, right: 16.0, bottom: 12.0, left: 16.0 }).into());
        }
        col.push(widgets::hr().into());
        col.push(self.table_view(ctx, d, inner_w, view_h));
        col.push(widgets::hr().into());
        if let Some(p) = self.pagination(ctx, d.sorted.len()) {
            col.push(container(p).padding([12, 16]).into());
        }
        panel(column(col)).into()
    }

    fn table_view<'a>(&'a self, ctx: &'a Ctx, d: &Arc<Derived>, inner_w: f32, view_h: f32) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let players: &'a [Player] = &ctx.data.players.players;
        let (from, to, _) = self.page_range(d.sorted.len());
        let len = to - from;
        let highlighted = ctx.highlighted().to_vec();
        let has_potential = d.scores.has_potential;
        let t = ctx.thresholds();

        // Attribute headers stay on one line (about 6.5 px a character at 12 px, plus padding).
        let attr_w = |k: scoutreporter_core::AttributeKey| (tr.attribute(k).chars().count() as f32 * 6.5 + 36.0).max(56.0);
        let mut fixed = 40.0 + 130.0 + 56.0 + 140.0 + 80.0 + 150.0 + 120.0 + 44.0 + highlighted.iter().map(|&k| attr_w(k)).sum::<f32>();
        if has_potential {
            fixed += 140.0;
        }
        if d.incumbent.is_some() {
            fixed += 90.0;
        }
        let name_w = if inner_w - fixed >= 200.0 { Width::Fill(1) } else { Width::Px(200.0) };

        let row_of = {
            let d = d.clone();
            move |i: usize| d.sorted[from + i] as usize
        };
        let mut cols: Vec<Column<'a, Message>> = Vec::new();
        {
            let d = d.clone();
            let selected: HashSet<String> = self.selected.iter().cloned().collect();
            cols.push(Column::new("", Width::Px(40.0)).cell(move |i| {
                let id = players[d.sorted[from + i] as usize].raw.unique_id.clone();
                let on = selected.contains(&id);
                checkbox(on).size(16).style(theme::check).on_toggle(move |_| Message::Toggle(id.clone())).into()
            }));
        }
        {
            let r = row_of.clone();
            cols.push(Column::new(tr.t("fm.terms.player"), name_w).sortable().ascending_first().cell(move |i| table::cell_strong(players[r(i)].raw.player.clone()).into()));
        }
        {
            let r = row_of.clone();
            cols.push(Column::new(tr.t("players.list.columns.position"), Width::Px(130.0)).sortable().ascending_first().cell(move |i| table::cell_small(players[r(i)].raw.position.clone()).into()));
        }
        {
            let r = row_of.clone();
            cols.push(Column::new(tr.t("fm.terms.age"), Width::Px(56.0)).end().sortable().ascending_first().cell(move |i| table::cell_text(players[r(i)].raw.age.to_string()).into()));
        }
        {
            let r = row_of.clone();
            let d = d.clone();
            let label = tr.t("players.list.columns.score");
            cols.push(Column::new(label.clone(), Width::Px(140.0)).end().sortable().cell(move |i| {
                let row = r(i);
                let avg = d.scores.avg[row];
                let (ranged, unknown) = d.index.estimated[row];
                let mut value: Vec<Element<'a, Message>> = Vec::new();
                if ranged + unknown > 0 {
                    value.push(
                        iced::widget::tooltip(
                            text("~").size(theme::SM).style(theme::muted),
                            container(widgets::small(estimated_title(ctx, ranged, unknown))).padding([4, 8]).style(theme::floating),
                            iced::widget::tooltip::Position::Top,
                        )
                        .into(),
                    );
                }
                value.push(text(ctx.tr.fixed(scale_score(avg), 2)).size(theme::SM).font(fonts::BOLD).into());
                let stamp = iced::widget::tooltip(
                    grade::stamp(avg, StampSize::Sm),
                    container(widgets::small(grade_title(ctx, &label, avg))).padding([4, 8]).style(theme::floating),
                    iced::widget::tooltip::Position::Top,
                );
                dir.row([dir.row(value).into(), stamp.into()]).spacing(8).align_y(Alignment::Center).into()
            }));
        }
        {
            let r = row_of.clone();
            let d = d.clone();
            cols.push(Column::new(tr.t("players.list.columns.vsAge"), Width::Px(80.0)).end().sortable().cell(move |i| {
                let row = r(i);
                let v = d.scores.avg[row] / d.index.age_bench[row];
                let good = v >= 1.0;
                text(pct(&ctx.tr, v)).size(theme::SM).font(if good { fonts::SEMIBOLD } else { fonts::REGULAR }).style(if good { theme::positive_text } else { theme::muted }).into()
            }));
        }
        if has_potential {
            let r = row_of.clone();
            let d = d.clone();
            let label = tr.t("fm.terms.potential");
            cols.push(Column::new(label.clone(), Width::Px(140.0)).end().sortable().cell(move |i| match d.scores.potential_avg(r(i)) {
                Some(pa) => {
                    let stamp = iced::widget::tooltip(
                        grade::stamp(pa, StampSize::Sm),
                        container(widgets::small(grade_title(ctx, &label, pa))).padding([4, 8]).style(theme::floating),
                        iced::widget::tooltip::Position::Top,
                    );
                    dir.row([text(ctx.tr.fixed(scale_score(pa), 2)).size(theme::SM).font(fonts::SEMIBOLD).into(), stamp.into()]).spacing(8).align_y(Alignment::Center).into()
                }
                None => text("\u{2013}").size(theme::SM).font(fonts::SEMIBOLD).into(),
            }));
        }
        if let Some(inc) = d.incumbent.clone() {
            let r = row_of.clone();
            let d = d.clone();
            cols.push(Column::new(tr.t("scouting.list.delta"), Width::Px(90.0)).end().sortable().cell(move |i| {
                let delta = d.scores.avg[r(i)] - inc.avg;
                let good = delta > 0.0;
                text(signed(&ctx.tr, delta, 1)).size(theme::SM).font(if good { fonts::SEMIBOLD } else { fonts::REGULAR }).style(if good { theme::positive_text } else { theme::muted }).into()
            }));
        }
        {
            let r = row_of.clone();
            let d = d.clone();
            cols.push(Column::new(tr.t("fm.terms.value"), Width::Px(150.0)).end().sortable().cell(move |i| {
                let row = r(i);
                fee_cell(ctx, d.index.fee[row], players[row].raw.transfer_value_range.as_deref())
            }));
        }
        {
            let r = row_of.clone();
            let d = d.clone();
            cols.push(Column::new(tr.t("fm.terms.wage"), Width::Px(120.0)).end().sortable().ascending_first().cell(move |i| {
                let row = r(i);
                match d.index.wage[row] {
                    None => text(ctx.tr.t("scouting.list.unknown")).size(theme::SMALL).font(super::ITALIC).style(theme::muted).into(),
                    Some(_) => table::cell_small(players[row].raw.wage.clone().unwrap_or_default()).into(),
                }
            }));
        }
        for k in highlighted {
            let r = row_of.clone();
            cols.push(Column::new(tr.attribute(k), Width::Px(attr_w(k))).end().sortable().cell(move |i| attribute::cell(players[r(i)].raw.attrs[k], &t, false, 28.0, 22.0)));
        }
        {
            let r = row_of.clone();
            let scope = d.dataset.scope.clone();
            let active = self.scouting.active_shortlist(&scope);
            let list_name = active.map(|l| l.name.clone());
            let ids: HashSet<String> = active.map(|l| l.entries.iter().map(|e| e.id.clone()).collect()).unwrap_or_default();
            cols.push(Column::new("", Width::Px(44.0)).center().cell(move |i| {
                let row = r(i);
                let p = &players[row];
                shortlists::toggle(ctx, &p.raw.player, ids.contains(&p.raw.unique_id), list_name.as_deref(), Message::Bookmark(row as u32))
            }));
        }

        let all_fixed = matches!(name_w, Width::Px(_));
        let table_h = match self.page_size {
            // The table fills most of the window and scrolls by itself.
            PageSize::All => (view_h - 140.0).max(320.0),
            PageSize::Rows(_) => len.max(1) as f32 * ROW_H + 34.0 + if all_fixed { 10.0 } else { 0.0 },
        };
        container(table::view(&self.table, len, cols, Message::Table, dir)).height(table_h).width(Length::Fill).into()
    }

    fn pagination<'a>(&'a self, ctx: &'a Ctx, total: usize) -> Option<Element<'a, Message>> {
        if total == 0 {
            return None;
        }
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let (from, to, count) = self.page_range(total);
        let page = match self.page_size {
            PageSize::All => 1,
            PageSize::Rows(_) => self.page.clamp(1, count),
        };
        let t = |k: &str| tr.t(&format!("common.pagination.{k}"));
        let range = widgets::rich::muted(
            tr.parts("common.pagination.range", &[("from", num((from + 1) as f64)), ("to", num(to as f64)), ("total", num(total as f64))]),
            vec![],
            ctx.colors(),
            theme::SMALL,
            dir,
        );
        let choices: Vec<SizeChoice> = PAGE_SIZES
            .iter()
            .map(|&size| SizeChoice { size, label: match size { PageSize::All => t("all"), PageSize::Rows(n) => tr.int(n as f64) } })
            .collect();
        let current = choices.iter().find(|c| c.size == self.page_size).cloned();
        let rows = dir.row([widgets::small(t("rows")).into(), pick_list(choices, current, Message::PageSize).text_size(theme::SMALL).padding([5, 8]).style(theme::select).menu_style(theme::menu).into()])
            .spacing(6)
            .align_y(Alignment::Center);
        let jump = self.jump.clone().unwrap_or_else(|| page.to_string());
        let go = dir
            .row([
                widgets::small(t("goTo")).into(),
                text_input("", &jump).on_input(Message::Jump).on_submit(Message::JumpGo).size(theme::SMALL).padding([5, 8]).width(56).style(theme::field).into(),
                btn::outline(t("go"), BSize::Sm).on_press(Message::JumpGo).into(),
            ])
            .spacing(6)
            .align_y(Alignment::Center);
        let left = dir.row([container(range).width(Length::Shrink).into(), rows.into(), go.into()]).spacing(16).align_y(Alignment::Center);
        let at_start = page <= 1;
        let at_end = page >= count;
        let chev = |g: Glyph| -> Element<'a, Message> { glyph(g, 16.0).into() };
        let (prev_g, next_g) = if dir.rtl { (Glyph::ChevronRight, Glyph::ChevronLeft) } else { (Glyph::ChevronLeft, Glyph::ChevronRight) };
        let nav_button = |content: Element<'a, Message>, style: fn(&Theme, button::Status) -> button::Style, msg: Option<Message>| -> Element<'a, Message> {
            button(container(content).center_y(Length::Fill)).height(32).padding([0, 10]).style(style).on_press_maybe(msg).into()
        };
        let label = |s: String| -> Element<'a, Message> { text(s).size(theme::SMALL).font(fonts::SEMIBOLD).into() };
        let right = dir
            .row([
                nav_button(label(t("first")), theme::button_ghost, (!at_start).then_some(Message::Page(1))),
                nav_button(dir.row([chev(prev_g), label(t("prev"))]).spacing(4).align_y(Alignment::Center).into(), theme::button_outline, (!at_start).then_some(Message::Page(page - 1))),
                container(dir.row([text(tr.int(page as f64)).size(theme::SMALL).font(fonts::SEMIBOLD).into(), widgets::small(format!("/ {}", tr.int(count as f64))).into()]).spacing(4))
                    .padding([0, 8])
                    .into(),
                nav_button(dir.row([label(t("next")), chev(next_g)]).spacing(4).align_y(Alignment::Center).into(), theme::button_outline, (!at_end).then_some(Message::Page(page + 1))),
                nav_button(label(t("last")), theme::button_ghost, (!at_end).then_some(Message::Page(count))),
            ])
            .spacing(4)
            .align_y(Alignment::Center);
        Some(dir.row([container(left).width(Length::Fill).into(), right.into()]).spacing(12).align_y(Alignment::Center).into())
    }
}

/// For the side-by-side checks: the first `n` rows as the table shows them (tab separated).
impl State {
    /// Build the list's widgets for a window of `size` `n` times (what a scroll step costs); ms each.
    pub fn bench(&self, ctx: &Ctx, size: Size, n: u32) -> f64 {
        let started = Instant::now();
        for _ in 0..n {
            std::hint::black_box(self.content(ctx, size));
        }
        started.elapsed().as_secs_f64() * 1000.0 / n as f64
    }

    pub fn dump(&self, ctx: &Ctx, n: usize) -> Vec<String> {
        use scoutreporter_core::grades::grade_for;
        use scoutreporter_core::scouting::fee::FeeStatus;
        let d = self.derived(ctx);
        let tr = &ctx.tr;
        d.sorted
            .iter()
            .take(n)
            .map(|&i| {
                let i = i as usize;
                let p = &ctx.data.players.players[i].raw;
                let avg = d.scores.avg[i];
                let mut cells = vec![
                    p.player.clone(),
                    p.position.clone(),
                    p.age.to_string(),
                    format!("{} {}", tr.fixed(scale_score(avg), 2), grade_for(avg).grade),
                    pct(tr, avg / d.index.age_bench[i]),
                ];
                if d.scores.has_potential {
                    cells.push(match d.scores.potential_avg(i) {
                        Some(pa) => format!("{} {}", tr.fixed(scale_score(pa), 2), grade_for(pa).grade),
                        None => "\u{2013}".into(),
                    });
                }
                if let Some(inc) = &d.incumbent {
                    cells.push(signed(tr, avg - inc.avg, 1));
                }
                cells.push(match d.index.fee[i] {
                    FeeStatus::Free => tr.t("scouting.fee.free"),
                    FeeStatus::Unknown => tr.t("scouting.fee.unknown"),
                    _ => p.transfer_value_range.clone().unwrap_or_default(),
                });
                cells.push(if d.index.wage[i].is_none() { tr.t("scouting.list.unknown") } else { p.wage.clone().unwrap_or_default() });
                cells.extend(ctx.highlighted().iter().map(|&k| p.attrs[k].to_string()));
                cells.join("\t")
            })
            .collect()
    }
}
