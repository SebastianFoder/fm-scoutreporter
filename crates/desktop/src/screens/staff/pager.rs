//! Paging under a list (PaginationControls.tsx): "1-25 of 812", rows per page (10, 25, 50, 100 or
//! All), go to a page, first / previous / next / last.
// MERGE: the Players workstream may build the same control; keep one.

use std::fmt;

use iced::widget::{column, container, pick_list, rich_text, span, text_input};
use iced::{Alignment, Element, Length};

use super::cells::{self, StaffIcon};
use crate::fonts;
use crate::i18n::{Tr, num};
use crate::rtl::Dir;
use crate::theme;
use crate::widgets::button::{self, Size};
use crate::widgets::{self, rich};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageSize {
    Rows(usize),
    All,
}

pub const SIZES: [PageSize; 5] = [PageSize::Rows(10), PageSize::Rows(25), PageSize::Rows(50), PageSize::Rows(100), PageSize::All];

/// Where paging stands. `page` is 1-based and may exceed the page count (the view clamps it).
#[derive(Clone, Debug)]
pub struct Pager {
    pub page: usize,
    pub size: PageSize,
    /// The "Go to" field while typing, for the page it was typed on.
    jump: Option<(usize, String)>,
}

impl Default for Pager {
    fn default() -> Self {
        Pager { page: 1, size: PageSize::Rows(25), jump: None }
    }
}

#[derive(Clone, Debug)]
pub enum Msg {
    Page(usize),
    Size(PageSize),
    Jump(String),
    Go,
}

impl Pager {
    pub fn page_count(&self, total: usize) -> usize {
        match self.size {
            PageSize::All => 1,
            PageSize::Rows(n) => total.div_ceil(n).max(1),
        }
    }

    pub fn current(&self, total: usize) -> usize {
        self.page.clamp(1, self.page_count(total))
    }

    /// The positions of the current page in a list of `total`.
    pub fn range(&self, total: usize) -> std::ops::Range<usize> {
        match self.size {
            PageSize::All => 0..total,
            PageSize::Rows(n) => {
                let start = ((self.current(total) - 1) * n).min(total);
                start..(start + n).min(total)
            }
        }
    }

    pub fn update(&mut self, msg: Msg, total: usize) {
        match msg {
            Msg::Page(p) => self.page = p.clamp(1, self.page_count(total)),
            Msg::Size(s) => {
                self.size = s;
                self.page = 1;
            }
            Msg::Jump(v) => self.jump = Some((self.current(total), v)),
            Msg::Go => {
                let value = self.jump_value(total);
                if let Ok(n) = value.trim().parse::<i64>() {
                    self.page = n.clamp(1, self.page_count(total) as i64) as usize;
                    self.jump = None;
                }
            }
        }
    }

    fn jump_value(&self, total: usize) -> String {
        match &self.jump {
            Some((p, v)) if *p == self.current(total) => v.clone(),
            _ => self.current(total).to_string(),
        }
    }
}

#[derive(Clone, PartialEq)]
struct SizeChoice(PageSize, String);

impl fmt::Display for SizeChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.1)
    }
}

/// The controls for a list of `total`; nothing when it is empty.
pub fn view<'a>(p: &Pager, total: usize, tr: &Tr, c: &crate::theme::Colors, dir: Dir) -> Element<'a, Msg> {
    if total == 0 {
        return column![].into();
    }
    let range = p.range(total);
    let (page, count) = (p.current(total), p.page_count(total));
    let label = |s: PageSize| match s {
        PageSize::All => tr.t("common.pagination.all"),
        PageSize::Rows(n) => tr.int(n as f64),
    };
    let choices: Vec<SizeChoice> = SIZES.iter().map(|&s| SizeChoice(s, label(s))).collect();
    let selected = choices.iter().find(|c| c.0 == p.size).cloned();
    let shown = rich::muted(
        tr.parts("common.pagination.range", &[("from", num((range.start + 1) as f64)), ("to", num(range.end as f64)), ("total", num(total as f64))]),
        vec![],
        c,
        theme::SMALL,
        dir,
    );
    let rows = dir
        .row([
            widgets::small(tr.t("common.pagination.rows")).into(),
            pick_list(choices, selected, |c: SizeChoice| Msg::Size(c.0)).text_size(theme::SMALL).padding([4, 8]).style(theme::select).menu_style(theme::menu).into(),
        ])
        .spacing(6)
        .align_y(Alignment::Center);
    let jump = text_input("", &p.jump_value(total)).on_input(Msg::Jump).on_submit(Msg::Go).size(theme::SMALL).padding([5, 8]).width(56).align_x(dir.end()).style(theme::field);
    let go = dir
        .row([widgets::small(tr.t("common.pagination.goTo")).into(), jump.into(), button::outline(tr.t("common.pagination.go"), Size::Sm).on_press(Msg::Go).into()])
        .spacing(6)
        .align_y(Alignment::Center);
    let left = dir.row([container(shown).width(Length::Shrink).into(), rows.into(), go.into()]).spacing(16).align_y(Alignment::Center);

    let first = button::ghost(tr.t("common.pagination.first"), Size::Sm).on_press_maybe((page > 1).then_some(Msg::Page(1)));
    let prev = cells::icon_button(StaffIcon::ChevronLeft, tr.t("common.pagination.prev"), theme::button_outline, true, false, dir).on_press_maybe((page > 1).then(|| Msg::Page(page - 1)));
    let next = cells::icon_button(StaffIcon::ChevronRight, tr.t("common.pagination.next"), theme::button_outline, true, true, dir).on_press_maybe((page < count).then(|| Msg::Page(page + 1)));
    let last = button::ghost(tr.t("common.pagination.last"), Size::Sm).on_press_maybe((page < count).then_some(Msg::Page(count)));
    // "1 / 2,939" as one line; right to left inside a right-to-left isolate, so it reads from the
    // right as the website's ("2,939 / 1" on screen), not in a mixed order.
    let (open, close) = if dir.rtl { ("\u{2067}", "\u{2069}") } else { ("", "") };
    let at = rich_text([
        span::<(), iced::Font>(open),
        span(tr.int(page as f64)).font(fonts::SEMIBOLD).color(c.ink),
        span(format!(" / {}", tr.int(count as f64))).font(fonts::REGULAR).color(c.muted),
        span(close),
    ])
    .size(theme::SMALL)
    .wrapping(iced::widget::text::Wrapping::None);
    let right = dir.row([first.into(), prev.into(), container(at).padding([0, 6]).into(), next.into(), last.into()]).spacing(4).align_y(Alignment::Center);
    let space: Element<'a, Msg> = iced::widget::space().width(Length::Fill).into();
    dir.row([left.into(), space, right.into()]).spacing(12).align_y(Alignment::Center).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_and_jumps() {
        let mut p = Pager::default();
        assert_eq!(p.page_count(0), 1);
        assert_eq!(p.range(60), 0..25);
        p.update(Msg::Page(3), 60);
        assert_eq!(p.range(60), 50..60);
        // Fewer rows later: the last page.
        assert_eq!(p.range(30), 25..30);
        p.update(Msg::Jump("9".into()), 60);
        p.update(Msg::Go, 60);
        assert_eq!(p.page, 3);
        p.update(Msg::Jump("x".into()), 60);
        p.update(Msg::Go, 60);
        assert_eq!(p.page, 3);
        p.update(Msg::Size(PageSize::All), 60);
        assert_eq!((p.page, p.range(60)), (1, 0..60));
    }
}
