//! The player list (Phase 3 replaces this). For now: every loaded player in the virtualised table
//! (name, age, position, CA, PA, best FM27 role grade), sortable, searchable by name, with
//! keyboard selection and a side panel on click. It shows the shared widgets working on real
//! data (40,000 rows).

use iced::widget::{Id, column, container, operation, text_input};
use iced::{Alignment, Element, Length, Task};
use scoutreporter_core::fm27::player_scores::fm27_player_scores;
use scoutreporter_core::settings::ColourConfig;
use scoutreporter_core::{AttributeKey, Player};

use crate::ctx::Ctx;
use crate::i18n::num;
use crate::screens::Action;
use crate::store::keys;
use crate::theme;
use crate::widgets::button::{self, Kind, Size};
use crate::widgets::grade::{self, StampSize};
use crate::widgets::table::{self, Column, Nav, SortDir, TableEvent, TableMsg, TableState, Width};
use crate::widgets::{self, attribute, overlay, page_header, position_map};
use crate::icons::Icon;

pub struct State {
    search: String,
    search_id: Id,
    /// Positions in `ctx.data.players.players`, filtered and sorted.
    order: Vec<u32>,
    table: TableState,
    /// The player in the side panel (an index into the dataset).
    panel: Option<u32>,
    generation: u64,
}

impl Default for State {
    fn default() -> Self {
        State {
            search: String::new(),
            search_id: Id::unique(),
            order: Vec::new(),
            table: TableState::new(30.0).with_sort(4, SortDir::Desc),
            panel: None,
            generation: u64::MAX,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Search(String),
    Table(TableMsg),
    ClosePanel,
    /// Open a player's profile (handled by the Players screen).
    Open(String),
}

fn sort_key(p: &Player, col: usize) -> i64 {
    match col {
        1 => p.raw.age as i64,
        3 => p.raw.current_ability.unwrap_or(0) as i64,
        4 => p.raw.potential_ability.unwrap_or(0) as i64,
        _ => 0,
    }
}

impl State {
    /// Filter and sort the dataset into `order`.
    fn rebuild(&mut self, ctx: &Ctx) {
        let players = &ctx.data.players.players;
        let q = self.search.trim().to_lowercase();
        let mut order: Vec<u32> = (0..players.len() as u32).filter(|&i| q.is_empty() || players[i as usize].raw.player.to_lowercase().contains(&q)).collect();
        if let Some((col, dir)) = self.table.sort {
            let cmp = |a: &u32, b: &u32| {
                let (pa, pb) = (&players[*a as usize], &players[*b as usize]);
                match col {
                    0 => pa.raw.player.to_lowercase().cmp(&pb.raw.player.to_lowercase()),
                    2 => pa.raw.position.cmp(&pb.raw.position),
                    c => sort_key(pa, c).cmp(&sort_key(pb, c)),
                }
            };
            order.sort_by(|a, b| if dir == SortDir::Asc { cmp(a, b) } else { cmp(b, a) });
        }
        self.order = order;
    }

    pub fn datasets_changed(&mut self, ctx: &Ctx) -> Task<Message> {
        self.generation = ctx.data.generation;
        self.panel = None;
        self.rebuild(ctx);
        self.table.reset()
    }

    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        if self.generation != ctx.data.generation {
            self.generation = ctx.data.generation;
            self.rebuild(ctx);
        }
        match msg {
            Message::Search(q) => {
                self.search = q;
                self.rebuild(ctx);
                Action::task(self.table.reset())
            }
            Message::Table(m) => {
                let (task, event) = self.table.update(m, self.order.len());
                match event {
                    Some(TableEvent::Sort(..)) => self.rebuild(ctx),
                    Some(TableEvent::Activate(i)) => self.panel = self.order.get(i).copied(),
                    _ => {}
                }
                Action::task(task.map(Message::Table))
            }
            Message::ClosePanel => {
                self.panel = None;
                Action::none()
            }
            Message::Open(_) => Action::none(),
        }
    }

    pub fn key(&mut self, key: &iced::keyboard::Key) -> Task<Message> {
        use iced::keyboard::{Key, key::Named};
        if let Key::Named(Named::Escape) = key {
            self.panel = None;
            return Task::none();
        }
        let Some(nav) = Nav::from_key(key) else { return Task::none() };
        let (task, event) = self.table.key(nav, self.order.len());
        if let Some(TableEvent::Activate(i) | TableEvent::Select(i)) = event
            && self.panel.is_some()
        {
            self.panel = self.order.get(i).copied();
        }
        if let Some(TableEvent::Activate(i)) = event {
            self.panel = self.order.get(i).copied();
        }
        task.map(Message::Table)
    }

    /// Focus the search field (Ctrl+F).
    pub fn focus_search(&self) -> Task<Message> {
        operation::focus(self.search_id.clone())
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let players = &ctx.data.players.players;
        // The app calls `datasets_changed` after every load, so `order` matches the dataset.
        let order_ref: &[u32] = if self.generation == ctx.data.generation { &self.order } else { &[] };
        let intro = widgets::para_muted(tr.t("players.home.intro"), dir).size(theme::TEXT).into();
        let search = text_input(&tr.t("players.list.searchPlaceholder"), &self.search)
            .id(self.search_id.clone())
            .on_input(Message::Search)
            .size(theme::SM)
            .padding([7, 10])
            .width(Length::Fixed(360.0))
            .style(theme::field);
        let search = if dir.rtl { search.align_x(iced::alignment::Horizontal::Right) } else { search };
        let count = widgets::small(tr.f("desktop.counts.players", &[("count", num(order_ref.len() as f64))]));
        let toolbar = dir.row([search.into(), count.into()]).spacing(12).align_y(Alignment::Center);

        let body: Element<'a, Message> = if players.is_empty() {
            widgets::panel(widgets::para_muted(tr.t("players.home.emptyDesktop"), dir)).padding([24, 16]).into()
        } else {
            let cols = columns(ctx, order_ref, players);
            widgets::panel(table::view(&self.table, order_ref.len(), cols, Message::Table, dir)).height(Length::Fill).into()
        };
        let content = column![page_header(tr.t("chrome.nav.players"), Some(intro), None, dir), toolbar, body].spacing(16).height(Length::Fill);
        let screen: Element<'a, Message> = container(container(content).max_width(1280).height(Length::Fill)).padding([24, 20]).center_x(Length::Fill).height(Length::Fill).into();
        match self.panel.and_then(|i| players.get(i as usize)) {
            Some(p) => overlay::side_panel(screen, side_panel(ctx, p), Message::ClosePanel, 420.0, dir),
            None => screen,
        }
    }
}

fn columns<'a>(ctx: &'a Ctx, order: &'a [u32], players: &'a [Player]) -> Vec<Column<'a, Message>> {
    let tr = &ctx.tr;
    let p = move |i: usize| &players[order[i] as usize];
    vec![
        Column::new(tr.t("fm.terms.player"), Width::Fill(3)).sortable().ascending_first().cell(move |i| table::cell_strong(p(i).raw.player.clone()).into()),
        Column::new(tr.t("fm.terms.age"), Width::Px(64.0)).end().sortable().ascending_first().cell(move |i| table::cell_text(p(i).raw.age.to_string()).into()),
        Column::new(tr.t("fm.terms.position"), Width::Fill(2)).sortable().ascending_first().cell(move |i| table::cell_text(p(i).raw.position.clone()).style(theme::muted).into()),
        Column::new(tr.t("desktop.growth.columns.ca"), Width::Px(64.0)).end().sortable().cell(move |i| table::cell_text(p(i).raw.current_ability.map(|v| v.to_string()).unwrap_or_default()).into()),
        Column::new("PA", Width::Px(64.0)).end().sortable().cell(move |i| table::cell_text(p(i).raw.potential_ability.map(|v| v.to_string()).unwrap_or_default()).into()),
        Column::new(tr.t("staff.bestRole"), Width::Px(96.0)).center().cell(move |i| grade::stamp(fm27_player_scores(p(i)).best.score, StampSize::Sm)),
    ]
}

/// The side panel: position map, the best role's grade, and the attributes with their colours.
fn side_panel<'a>(ctx: &'a Ctx, p: &'a Player) -> Element<'a, Message> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let t = ColourConfig::load(ctx.store.get(keys::ATTRIBUTE_COLOR_PROFILES)).thresholds();
    let scores = fm27_player_scores(p);
    let estimated = |k: AttributeKey| p.raw.estimated_attributes.as_ref().is_some_and(|e| e.contains(&k));
    let attr_rows = AttributeKey::ALL.iter().take(14).map(|&k| {
        let label: Element<'a, Message> = widgets::sm(tr.attribute(k)).width(Length::Fill).align_x(dir.text_start()).into();
        dir.row([label, attribute::cell(p.raw.attrs[k], &t, estimated(k), 30.0, 22.0)]).spacing(8).align_y(Alignment::Center).into()
    });
    let head = dir
        .row([
            column![widgets::section_title(p.raw.player.clone()), widgets::small(format!("{} · {}", p.raw.age, p.raw.position))].spacing(2).width(Length::Fill).into(),
            button::icon(Icon::X, Kind::Icon, Size::Sm).on_press(Message::ClosePanel).into(),
        ])
        .align_y(Alignment::Start);
    let summary = dir
        .row([
            position_map::view(&p.raw.position, 90.0),
            column![widgets::small(scores.best.name), grade::stamp(scores.best.score, StampSize::Lg)].spacing(4).into(),
        ])
        .spacing(16)
        .align_y(Alignment::Center);
    let open = button::outline(tr.t("players.list.selectPlayer"), Size::Sm).on_press(Message::Open(p.raw.unique_id.clone()));
    let body = column![head, summary, column(attr_rows).spacing(4), open].spacing(14).padding(16);
    iced::widget::scrollable(body).style(theme::scrollbars).height(Length::Fill).into()
}
