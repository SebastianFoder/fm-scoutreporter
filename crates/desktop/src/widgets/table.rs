//! A virtualised table for long lists (40,000 players): fixed row height, only the rows in view
//! (plus a few) are built, a header that stays put while the rows scroll, sortable columns, column
//! widths, a click on a row, and keyboard selection.
//!
//! The screen owns the data and its order; the table only sees a length and builds cells by
//! position. Keep the sorted and filtered order as a `Vec<u32>` of indices into the dataset and
//! look rows up in the cell closures:
//!
//! ```ignore
//! // state: table: TableState, order: Vec<u32>
//! let columns = vec![
//!     Column::new(tr.t("fm.terms.player"), Width::Fill(3)).sortable().cell(|i| body(&players[order[i] as usize].raw.player).into()),
//!     Column::new(tr.t("fm.terms.age"), Width::Px(60.0)).end().sortable().cell(|i| ...),
//! ];
//! table::view(&self.table, order.len(), columns, 30.0, Message::Table, ctx.dir)
//!
//! // update:
//! Message::Table(m) => {
//!     let (task, event) = self.table.update(m, self.order.len());
//!     match event { Some(TableEvent::Sort(col, dir)) => { /* re-sort self.order */ }, Some(TableEvent::Activate(i)) => ..., _ => {} }
//!     Action::task(task.map(Message::Table))
//! }
//! // key (from the screen's `key` handler, keys no text field took):
//! let (task, event) = self.table.key(nav, self.order.len());
//! ```
//!
//! Sorting is the screen's job (it knows the data): [`TableEvent::Sort`] says which column and
//! direction; [`TableState::sort`] shows the arrow and the underline. Columns are laid out by
//! [`Width`]: when every column has a fixed width and they are wider than the window, the table
//! scrolls sideways and the header follows.
//!
//! Headers stay on one line: a label that does not fit is cut with "…" and shows in full on hover
//! (`Column::title`, or the label itself), and [`Column::tip`] explains a column.
//!
//! Two layouts:
//! - virtualised (default): the table fills its box and scrolls inside it, building only the rows
//!   in view. For long lists ("All" of 40,000 players). A table that scrolls sideways leaves
//!   [`SCROLLBAR_ROOM`] under its last row, so the horizontal scrollbar does not cover it.
//! - in the page ([`TableState::in_page`]): every row of the current page is laid out in the
//!   screen's own scrolling page, as on the website; no scrollbar of its own (a wide table still
//!   scrolls sideways, header and rows together). For paged lists of up to a few hundred rows.

use std::ops::Range;

use iced::widget::scrollable::{Anchor, Direction, Scrollbar, Viewport};
use iced::widget::{Id, button, column, container, operation, scrollable, space, text};
use iced::{Alignment, Element, Length, Padding, Task};

use crate::fonts;
use crate::icons::{self, Icon};
use crate::rtl::Dir;
use crate::theme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SortDir {
    Asc,
    #[default]
    Desc,
}

impl SortDir {
    pub fn flip(self) -> SortDir {
        match self {
            SortDir::Asc => SortDir::Desc,
            SortDir::Desc => SortDir::Asc,
        }
    }
}

/// A column's width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Width {
    /// Exactly this many px.
    Px(f32),
    /// A share of what the fixed columns leave.
    Fill(u16),
}

/// Where a column's cells sit: text at the reading start, numbers at the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

type Cell<'a, M> = Box<dyn Fn(usize) -> Element<'a, M> + 'a>;

pub struct Column<'a, M> {
    pub header: String,
    pub width: Width,
    pub align: Align,
    pub sortable: bool,
    /// First sort direction when this column is picked (numbers: descending; names: ascending).
    pub first_dir: SortDir,
    /// A label over this column and its neighbours with the same one (a second header row).
    pub group: Option<String>,
    /// Shown when the header is hovered (the full name of an abbreviated column).
    pub tip: Option<String>,
    /// The header's hover title (the website's `title`), shown after a moment; the label itself
    /// when not set, so a label cut with "…" can still be read.
    pub title: Option<String>,
    /// Header in bold ink instead of muted (highlighted columns).
    pub strong: bool,
    /// A line at the column's start edge (`border-s`: the first column of a group).
    pub border_start: bool,
    /// Horizontal padding of the body cells, when not the table's.
    pub pad: Option<f32>,
    cell: Cell<'a, M>,
}

impl<'a, M: 'a> Column<'a, M> {
    pub fn new(header: impl Into<String>, width: Width) -> Self {
        Column {
            header: header.into(),
            width,
            align: Align::Start,
            sortable: false,
            first_dir: SortDir::Desc,
            group: None,
            tip: None,
            title: None,
            strong: false,
            border_start: false,
            pad: None,
            cell: Box::new(|_| space().into()),
        }
    }

    pub fn group(mut self, label: impl Into<String>) -> Self {
        self.group = Some(label.into());
        self
    }

    /// A tooltip on the header, shown at once (explains the column).
    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        self.tip = Some(tip.into());
        self
    }

    /// The header's hover title, shown after a moment (the website's `title` attribute).
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn strong(mut self, strong: bool) -> Self {
        self.strong = strong;
        self
    }

    /// A line at the start edge, in the header, the group row and every row.
    pub fn border_start(mut self, on: bool) -> Self {
        self.border_start = on;
        self
    }

    /// Horizontal padding of the body cells (`px-1`: 4).
    pub fn pad(mut self, px: f32) -> Self {
        self.pad = Some(px);
        self
    }

    /// Cells at the reading end (numbers).
    pub fn end(mut self) -> Self {
        self.align = Align::End;
        self
    }

    pub fn center(mut self) -> Self {
        self.align = Align::Center;
        self
    }

    pub fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }

    /// Sort ascending first (text columns).
    pub fn ascending_first(mut self) -> Self {
        self.first_dir = SortDir::Asc;
        self
    }

    /// The cell for the row at position `i` (in the screen's order).
    pub fn cell(mut self, f: impl Fn(usize) -> Element<'a, M> + 'a) -> Self {
        self.cell = Box::new(f);
        self
    }
}

#[derive(Clone, Debug)]
pub enum TableMsg {
    Scrolled(Viewport),
    Click(usize),
    /// A header click: the column, and its first sort direction.
    Header(usize, SortDir),
}

/// What the screen should act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableEvent {
    /// The selection moved (keyboard).
    Select(usize),
    /// A row was clicked, or Enter pressed on the selected row.
    Activate(usize),
    /// Sort by this column, in this direction (already set in [`TableState::sort`]).
    Sort(usize, SortDir),
}

/// Keyboard moves (from keys no text field took).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    Enter,
}

impl Nav {
    /// The move for a key, if any.
    pub fn from_key(key: &iced::keyboard::Key) -> Option<Nav> {
        use iced::keyboard::key::Named;
        match key.as_ref() {
            iced::keyboard::Key::Named(Named::ArrowUp) => Some(Nav::Up),
            iced::keyboard::Key::Named(Named::ArrowDown) => Some(Nav::Down),
            iced::keyboard::Key::Named(Named::PageUp) => Some(Nav::PageUp),
            iced::keyboard::Key::Named(Named::PageDown) => Some(Nav::PageDown),
            iced::keyboard::Key::Named(Named::Home) => Some(Nav::Home),
            iced::keyboard::Key::Named(Named::End) => Some(Nav::End),
            iced::keyboard::Key::Named(Named::Enter) => Some(Nav::Enter),
            _ => None,
        }
    }
}

/// Rows built beyond the visible ones, above and below.
const OVERSCAN: usize = 4;
/// Room for a scrolling table's scrollbars (8 px and a gap): under the last row, so the
/// horizontal scrollbar does not cover it, and the column screens keep free at the vertical one.
pub const SCROLLBAR_ROOM: f32 = 10.0;
/// Assumed viewport height until the table has been laid out once.
const FIRST_VIEWPORT: f32 = 1200.0;

#[derive(Clone, Debug)]
pub struct TableState {
    pub selected: Option<usize>,
    /// The column sorted by, and the direction (shown as an arrow).
    pub sort: Option<(usize, SortDir)>,
    pub row_height: f32,
    offset_y: f32,
    offset_x: f32,
    viewport_h: f32,
    /// The rows scroll sideways too: the horizontal scrollbar is over the bottom of the view.
    scrolls_x: bool,
    /// Laid out in the page instead of scrolling in its own box.
    in_page: bool,
    body: Id,
    header: Id,
}

impl TableState {
    pub fn new(row_height: f32) -> Self {
        TableState {
            selected: None,
            sort: None,
            row_height,
            offset_y: 0.0,
            offset_x: 0.0,
            viewport_h: FIRST_VIEWPORT,
            scrolls_x: false,
            in_page: false,
            body: Id::unique(),
            header: Id::unique(),
        }
    }

    pub fn with_sort(mut self, column: usize, dir: SortDir) -> Self {
        self.sort = Some((column, dir));
        self
    }

    /// Lay every row out in the screen's page (which scrolls) instead of scrolling inside the
    /// table: `TableState::new(36.0).in_page()`. For paged lists; keep the default for "All".
    pub fn in_page(mut self) -> Self {
        self.in_page = true;
        self
    }

    /// Switch between the two layouts (a page size of "All" wants the virtualised one).
    pub fn set_in_page(&mut self, in_page: bool) {
        self.in_page = in_page;
    }

    pub fn is_in_page(&self) -> bool {
        self.in_page
    }

    /// The rows to build for a list of `len`.
    pub fn visible(&self, len: usize) -> Range<usize> {
        if self.in_page {
            return 0..len;
        }
        let h = self.row_height.max(1.0);
        let count = (self.viewport_h / h).ceil() as usize + 2 * OVERSCAN + 1;
        // An offset from longer data (before the scrollable clamps it) still shows the last rows.
        let first = ((self.offset_y / h).floor() as usize).saturating_sub(OVERSCAN).min(len.saturating_sub(count));
        first..(first + count).min(len)
    }

    /// Back to the top with nothing selected (new data, new filters).
    pub fn reset<T: Send + 'static>(&mut self) -> Task<T> {
        self.selected = None;
        self.offset_y = 0.0;
        operation::scroll_to(self.body.clone(), operation::AbsoluteOffset { x: None, y: Some(0.0) })
    }

    pub fn update(&mut self, msg: TableMsg, len: usize) -> (Task<TableMsg>, Option<TableEvent>) {
        match msg {
            TableMsg::Scrolled(v) => {
                let o = v.absolute_offset();
                self.viewport_h = v.bounds().height;
                self.scrolls_x = v.content_bounds().width > v.bounds().width + 0.5;
                self.offset_y = o.y;
                let task = if (o.x - self.offset_x).abs() > 0.5 {
                    self.offset_x = o.x;
                    operation::scroll_to(self.header.clone(), operation::AbsoluteOffset { x: Some(o.x), y: None })
                } else {
                    Task::none()
                };
                (task, None)
            }
            TableMsg::Click(i) if i < len => {
                self.selected = Some(i);
                (Task::none(), Some(TableEvent::Activate(i)))
            }
            TableMsg::Click(_) => (Task::none(), None),
            TableMsg::Header(col, first_dir) => {
                let dir = match self.sort {
                    Some((c, d)) if c == col => d.flip(),
                    _ => first_dir,
                };
                self.sort = Some((col, dir));
                (Task::none(), Some(TableEvent::Sort(col, dir)))
            }
        }
    }

    /// Move the selection by a key; scrolls the selected row into view.
    pub fn key(&mut self, nav: Nav, len: usize) -> (Task<TableMsg>, Option<TableEvent>) {
        if len == 0 {
            return (Task::none(), None);
        }
        let page = ((self.viewport_h / self.row_height).floor() as usize).max(1);
        let cur = self.selected;
        let next = match nav {
            Nav::Enter => return (Task::none(), cur.filter(|&i| i < len).map(TableEvent::Activate)),
            Nav::Up => cur.map_or(0, |i| i.saturating_sub(1)),
            Nav::Down => cur.map_or(0, |i| (i + 1).min(len - 1)),
            Nav::PageUp => cur.map_or(0, |i| i.saturating_sub(page)),
            Nav::PageDown => cur.map_or(0, |i| (i + page).min(len - 1)),
            Nav::Home => 0,
            Nav::End => len - 1,
        };
        self.selected = Some(next);
        (self.scroll_into_view(next), Some(TableEvent::Select(next)))
    }

    fn scroll_into_view(&mut self, i: usize) -> Task<TableMsg> {
        let top = i as f32 * self.row_height;
        // A row is in view above the horizontal scrollbar (the last one with the room under it).
        let room = if self.scrolls_x { SCROLLBAR_ROOM } else { 0.0 };
        let bottom = top + self.row_height + room;
        let y = if top < self.offset_y {
            top
        } else if bottom > self.offset_y + self.viewport_h {
            bottom - self.viewport_h
        } else {
            return Task::none();
        };
        self.offset_y = y.max(0.0);
        operation::scroll_to(self.body.clone(), operation::AbsoluteOffset { x: None, y: Some(self.offset_y) })
    }
}

fn length(w: Width) -> Length {
    match w {
        Width::Px(px) => Length::Fixed(px),
        Width::Fill(p) => Length::FillPortion(p),
    }
}

fn h_align(a: Align, dir: Dir) -> iced::alignment::Horizontal {
    match a {
        Align::Start => dir.start(),
        Align::Center => iced::alignment::Horizontal::Center,
        Align::End => dir.end(),
    }
}

/// Horizontal padding inside each cell (each side).
pub const CELL_PAD: f32 = 10.0;
/// Header height, its 2px underline included.
pub const HEADER_H: f32 = 32.0;
/// Header text: `.data-table thead th` (0.8rem, condensed semibold).
pub const HEADER_TEXT: f32 = 12.8;
/// The sort arrow and its gap, after a sorted column's label.
pub const SORT_ARROW_W: f32 = 3.0 + 13.0;

/// The width a header label needs on one line (without padding or arrow), for screens that size
/// columns from their content.
pub fn header_label_width(label: &str) -> f32 {
    crate::widgets::text_width(label, HEADER_TEXT, fonts::SECTION)
}

/// The table: header, then the rows of a list of `len`.
pub fn view<'a, M: Clone + 'a>(
    state: &'a TableState,
    len: usize,
    columns: Vec<Column<'a, M>>,
    on_msg: impl Fn(TableMsg) -> M + Clone + 'a,
    dir: Dir,
) -> Element<'a, M> {
    let h = state.row_height;
    let fixed = columns.iter().all(|c| matches!(c.width, Width::Px(_)));
    let total: f32 = columns.iter().map(|c| if let Width::Px(px) = c.width { px } else { 0.0 }).sum();
    let table_width = if fixed { Length::Fixed(total) } else { Length::Fill };

    // Header: one line each, cut with "…" when narrow; the sorted column in ink, underlined.
    let headers: Vec<Element<'a, M>> = columns
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let sorted = state.sort.filter(|(col, _)| *col == i).map(|(_, d)| d);
            let label = crate::widgets::ellipsis(c.header.clone()).size(HEADER_TEXT).font(if c.strong { fonts::CONDENSED_HEAVY } else { fonts::SECTION });
            let label = if c.strong || sorted.is_some() { label.style(theme::ink) } else { label.style(theme::muted) };
            let content: Element<'a, M> = match sorted {
                Some(d) => {
                    let arrow = icons::icon(if d == SortDir::Asc { Icon::ArrowUp } else { Icon::ArrowDown }, 13.0).style(icons::ink);
                    dir.row([label.into(), arrow.into()]).spacing(3).align_y(Alignment::Center).into()
                }
                None => label.into(),
            };
            let cell = container(content).width(Length::Fill).align_x(h_align(c.align, dir)).padding([0.0, CELL_PAD]);
            let underline = container(space()).width(Length::Fill).height(2).style(move |t: &iced::Theme| container::Style {
                background: sorted.map(|_| theme::colors(t).series1.into()),
                ..Default::default()
            });
            let cell = column![container(cell).height(HEADER_H - 2.0).center_y(Length::Fixed(HEADER_H - 2.0)), underline].width(Length::Fill);
            let el: Element<'a, M> = if c.sortable {
                let msg = on_msg(TableMsg::Header(i, c.first_dir));
                let b = button(cell).padding(0).width(length(c.width)).height(HEADER_H).style(theme::header_button).on_press(msg.clone());
                crate::widgets::focusable(b, msg).radius(0.0).into()
            } else {
                container(cell).width(length(c.width)).height(HEADER_H).into()
            };
            let el = start_line(el, c.border_start, c.width, HEADER_H, dir);
            use iced::widget::tooltip::Position;
            match (&c.tip, &c.title) {
                (Some(tip), _) => crate::widgets::tip(el, tip.clone(), Position::Bottom),
                (None, Some(title)) => crate::widgets::title_tip(el, title.clone(), Position::Bottom),
                (None, None) if !c.header.trim().is_empty() => crate::widgets::title_tip(el, c.header.clone(), Position::Bottom),
                (None, None) => el,
            }
        })
        .collect();
    let header_row: Element<'a, M> = if columns.iter().any(|c| c.group.is_some()) {
        column![group_row(&columns, dir).width(table_width), dir.row(headers).width(table_width)].into()
    } else {
        dir.row(headers).width(table_width).into()
    };
    let header_row = container(header_row).style(theme::table_header);
    // Right to left, a wide table starts scrolled to its right end (where the first column is).
    let anchor_x = if dir.rtl { Anchor::End } else { Anchor::Start };
    if state.in_page {
        return in_page(state, len, &columns, header_row.into(), on_msg, dir, fixed, table_width, anchor_x);
    }
    let header: Element<'a, M> = if fixed {
        scrollable(header_row)
            .id(state.header.clone())
            .direction(Direction::Horizontal(Scrollbar::hidden()))
            .anchor_x(anchor_x)
            .width(Length::Fill)
            .into()
    } else {
        header_row.width(Length::Fill).into()
    };

    // Rows in view, between two spacers that stand in for the rest.
    let range = state.visible(len);
    let mut body = column![space().height(range.start as f32 * h)].width(table_width);
    for i in range.clone() {
        body = body.push(row(state, &columns, i, &on_msg, dir, table_width));
    }
    body = body.push(space().height(len.saturating_sub(range.end) as f32 * h));
    // Room under the last row for the horizontal scrollbar, which lies over the rows.
    if fixed {
        body = body.push(space().height(SCROLLBAR_ROOM));
    }

    let on_scroll = on_msg.clone();
    let direction = if fixed {
        Direction::Both { vertical: Scrollbar::new().width(8).scroller_width(8), horizontal: Scrollbar::new().width(8).scroller_width(8) }
    } else {
        Direction::Vertical(Scrollbar::new().width(8).scroller_width(8))
    };
    let body = scrollable(body)
        .id(state.body.clone())
        .direction(direction)
        .anchor_x(anchor_x)
        .on_scroll(move |v| on_scroll(TableMsg::Scrolled(v)))
        .style(theme::scrollbars)
        .width(Length::Fill)
        .height(Length::Fill);

    column![header, crate::widgets::hr(), body].width(Length::Fill).height(Length::Fill).into()
}

/// Row `i`: its cells in a button (click selects and activates).
fn row<'a, M: Clone + 'a>(state: &TableState, columns: &[Column<'a, M>], i: usize, on_msg: &impl Fn(TableMsg) -> M, dir: Dir, table_width: Length) -> Element<'a, M> {
    let h = state.row_height;
    let cells: Vec<Element<'a, M>> = columns
        .iter()
        .map(|c| {
            let el = container((c.cell)(i)).width(length(c.width)).height(h).align_x(h_align(c.align, dir)).center_y(Length::Fixed(h)).padding(Padding::from([0.0, c.pad.unwrap_or(CELL_PAD)])).clip(true).into();
            start_line(el, c.border_start, c.width, h, dir)
        })
        .collect();
    let selected = state.selected == Some(i);
    button(dir.row(cells).width(table_width).height(h)).padding(0).width(table_width).style(theme::table_row(selected, i % 2 == 1)).on_press(on_msg(TableMsg::Click(i))).into()
}

/// [`view`] laid out in the page: every row, no box of its own; a wide table scrolls sideways as a
/// whole, its scrollbar under the last row rather than over it.
#[allow(clippy::too_many_arguments)]
fn in_page<'a, M: Clone + 'a>(
    state: &'a TableState,
    len: usize,
    columns: &[Column<'a, M>],
    header: Element<'a, M>,
    on_msg: impl Fn(TableMsg) -> M + Clone + 'a,
    dir: Dir,
    fixed: bool,
    table_width: Length,
    anchor_x: Anchor,
) -> Element<'a, M> {
    let rows = (0..len).map(|i| row(state, columns, i, &on_msg, dir, table_width));
    let table = column![header, crate::widgets::hr(), column(rows).width(table_width)].width(table_width);
    if !fixed {
        return table.width(Length::Fill).into();
    }
    let on_scroll = on_msg.clone();
    scrollable(table)
        .id(state.body.clone())
        .direction(Direction::Horizontal(Scrollbar::new().width(8).scroller_width(8).spacing(4)))
        .anchor_x(anchor_x)
        .on_scroll(move |v| on_scroll(TableMsg::Scrolled(v)))
        .style(theme::scrollbars)
        .width(Length::Fill)
        .into()
}

/// The group labels over runs of columns with the same [`Column::group`], centred in bold ink.
fn group_row<'a, M: 'a>(columns: &[Column<'a, M>], dir: Dir) -> iced::widget::Row<'a, M> {
    let mut spans: Vec<(Option<&String>, Width, bool)> = Vec::new();
    for c in columns {
        match spans.last_mut() {
            Some((g, w, _)) if *g == c.group.as_ref() && !c.border_start => {
                *w = match (*w, c.width) {
                    (Width::Px(a), Width::Px(b)) => Width::Px(a + b),
                    (Width::Fill(a), Width::Fill(b)) => Width::Fill(a + b),
                    (a, _) => a,
                }
            }
            _ => spans.push((c.group.as_ref(), c.width, c.border_start)),
        }
    }
    let cells = spans.into_iter().map(|(g, w, line)| {
        let label = crate::widgets::ellipsis(g.cloned().unwrap_or_default()).size(HEADER_TEXT).font(fonts::CONDENSED_HEAVY).style(theme::ink);
        start_line(container(label).width(length(w)).height(24).center_x(length(w)).center_y(Length::Fixed(24.0)).into(), line, w, 24.0, dir)
    });
    dir.row(cells)
}

/// `el` with a 1px line at its start edge when `on` (inside its width).
fn start_line<'a, M: 'a>(el: Element<'a, M>, on: bool, w: Width, h: f32, dir: Dir) -> Element<'a, M> {
    if !on {
        return el;
    }
    let line = container(container(space()).width(1).height(h).style(theme::divider)).width(Length::Fill).height(h).align_x(dir.start());
    iced::widget::stack![el, line].width(length(w)).height(h).into()
}

/// Text for a cell: one line, cut at the column's edge (`text-sm`).
pub fn cell_text<'a>(s: impl text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    crate::widgets::sm(s).wrapping(text::Wrapping::None)
}

/// Semibold text for a cell (names).
pub fn cell_strong<'a>(s: impl text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    crate::widgets::strong(s).wrapping(text::Wrapping::None)
}

/// Muted 13px text for a cell.
pub fn cell_small<'a>(s: impl text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    crate::widgets::small(s).wrapping(text::Wrapping::None)
}

/// A row of cells for a short, non-virtualised list (settings tables, a few dozen rows), with the
/// same look. Prefer [`view`] for anything long.
pub fn simple_row<'a, M: 'a>(cells: Vec<Element<'a, M>>, dir: Dir) -> Element<'a, M> {
    dir.row(cells).spacing(0).align_y(Alignment::Center).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_rows_in_view_are_built() {
        let mut t = TableState::new(30.0);
        t.viewport_h = 600.0;
        assert_eq!(t.visible(40_000), 0..29);
        t.offset_y = 30.0 * 20_000.0;
        let r = t.visible(40_000);
        assert_eq!(r.start, 20_000 - OVERSCAN);
        assert!(r.len() <= 30);
        assert_eq!(t.visible(10), 0..10);
        t.offset_y = 1e9;
        assert_eq!(t.visible(10), 0..10);
        assert_eq!(t.visible(40_000).end, 40_000);
    }

    #[test]
    fn the_last_row_stays_above_a_horizontal_scrollbar() {
        let mut t = TableState::new(30.0);
        t.viewport_h = 300.0;
        t.scrolls_x = true;
        let _ = t.key(Nav::End, 100);
        // As far as the room under the last row lets the rows scroll.
        assert_eq!(t.offset_y, 100.0 * 30.0 + SCROLLBAR_ROOM - 300.0);
        t.scrolls_x = false;
        let _ = t.key(Nav::Home, 100);
        let _ = t.key(Nav::End, 100);
        assert_eq!(t.offset_y, 100.0 * 30.0 - 300.0);
    }

    #[test]
    fn in_the_page_every_row_is_built() {
        let mut t = TableState::new(30.0).in_page();
        t.viewport_h = 300.0;
        t.offset_y = 3000.0;
        assert_eq!(t.visible(250), 0..250);
        t.set_in_page(false);
        assert!(t.visible(250).len() < 250);
    }

    #[test]
    fn keys_move_the_selection_and_clicks_activate() {
        let mut t = TableState::new(30.0);
        t.viewport_h = 300.0;
        assert_eq!(t.key(Nav::Down, 100).1, Some(TableEvent::Select(0)));
        assert_eq!(t.key(Nav::Down, 100).1, Some(TableEvent::Select(1)));
        assert_eq!(t.key(Nav::PageDown, 100).1, Some(TableEvent::Select(11)));
        // Scrolled so the selected row is at the bottom of the view.
        assert_eq!(t.offset_y, 12.0 * 30.0 - 300.0);
        assert_eq!(t.key(Nav::End, 100).1, Some(TableEvent::Select(99)));
        assert_eq!(t.key(Nav::Down, 100).1, Some(TableEvent::Select(99)));
        assert_eq!(t.key(Nav::Home, 100).1, Some(TableEvent::Select(0)));
        assert_eq!(t.offset_y, 0.0);
        assert_eq!(t.key(Nav::Enter, 100).1, Some(TableEvent::Activate(0)));
        assert_eq!(t.update(TableMsg::Click(5), 100).1, Some(TableEvent::Activate(5)));
        assert_eq!(t.selected, Some(5));
        assert_eq!(t.update(TableMsg::Header(2, SortDir::Desc), 100).1, Some(TableEvent::Sort(2, SortDir::Desc)));
        assert_eq!(t.update(TableMsg::Header(2, SortDir::Desc), 100).1, Some(TableEvent::Sort(2, SortDir::Asc)));
        assert_eq!(t.update(TableMsg::Header(0, SortDir::Asc), 100).1, Some(TableEvent::Sort(0, SortDir::Asc)));
    }
}
