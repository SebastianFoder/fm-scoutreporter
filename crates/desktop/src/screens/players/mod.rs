//! Players (Phase 3, workstream 1): the list (columns, sorting, filters, search, paging and "All"),
//! scouting criteria and saved filters, shortlists, the side panel, the profile with FM27 roles,
//! potential and development plan, and compare. Spec: packages/ui/components/AttributeModeHome.tsx,
//! features/attribute and features/scouting (React); crates/ui/src/features/players on
//! `rust-rewrite` (Leptos).
//!
//! Three views: `list` (with the side panel), `profile`, `compare`. `Request::OpenPlayer(id)` from
//! any screen lands in [`State::open`] (the full page); `Request::PlayersSearch(query)` and
//! `Request::ComparePlayers(query)` take the web app's URL queries (Squad's "Find targets" and
//! "Compare"). The player side panel is [`panel::Panel`]: other screens show it over themselves.

pub mod compare;
mod criteria;
mod dropdown;
mod fm27;
pub mod list;
mod measure;
pub mod model;
pub mod panel;
pub mod profile;
mod shortlists;
mod source;

use iced::{Element, Task};
use scoutreporter_i18n::NumberOptions;
use scoutreporter_i18n::Part;
use scoutreporter_i18n::number::format_number;

use crate::ctx::Ctx;
use crate::i18n::{Tr, s};
use crate::screens::Action;
use crate::screens::staff::pager as staff_pager;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    List,
    /// A player's profile, by Unique ID.
    Profile(String),
    Compare,
}

#[derive(Default)]
pub struct State {
    pub view: View,
    /// Where the profile's back button goes.
    back: View,
    pub list: list::State,
    pub profile: profile::State,
    pub compare: compare::State,
}

#[derive(Clone, Debug)]
pub enum Message {
    List(list::Message),
    Profile(profile::Message),
    Compare(compare::Message),
    Show(View),
}

impl State {
    /// Show a player's profile (from any screen).
    pub fn open(&mut self, id: String) -> Task<Message> {
        self.show_profile(id);
        Task::none()
    }

    fn show_profile(&mut self, id: String) {
        if !matches!(self.view, View::Profile(_)) {
            self.back = self.view.clone();
        }
        self.profile.potential = false;
        self.view = View::Profile(id);
    }

    /// Search the list with a web-app list query (Squad's "Find targets": `pos=DC&slot=DC&role=..&ref=..`).
    pub fn search(&mut self, query: &str, ctx: &Ctx) -> Task<Message> {
        self.view = View::List;
        self.list.apply_query(query, ctx).map(Message::List)
    }

    /// Compare players from a web-app compare query (`ids=1,2&slot=..&role=..&ref=..`).
    pub fn compare_query(&mut self, query: &str) -> Task<Message> {
        self.compare.start(query);
        self.view = View::Compare;
        Task::none()
    }

    /// The Players tab was opened: settings may have changed meanwhile.
    pub fn shown(&mut self, ctx: &Ctx) {
        self.list.shown(ctx);
    }

    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        match msg {
            Message::List(list::Message::CompareIds(query)) => {
                self.compare.start(&query);
                self.view = View::Compare;
                Action::none()
            }
            Message::List(m) => self.list.update(m, ctx).map(Message::List),
            Message::Profile(profile::Message::Back) => {
                self.view = std::mem::take(&mut self.back);
                Action::none()
            }
            Message::Profile(m) => self.profile.update(m, ctx).map(Message::Profile),
            Message::Compare(compare::Message::Back) => {
                self.view = View::List;
                Action::none()
            }
            Message::Compare(m) => self.compare.update(m, ctx).map(Message::Compare),
            Message::Show(v) => {
                self.view = v;
                Action::none()
            }
        }
    }

    /// Keys no text field took (arrows move the list's selection).
    pub fn key(&mut self, key: &iced::keyboard::Key, ctx: &Ctx) -> Task<Message> {
        match self.view {
            View::List => self.list.key(key, ctx).map(Message::List),
            View::Compare if self.compare.panel.key(key) => Task::none(),
            View::Profile(_) | View::Compare => match key {
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape) => {
                    self.view = if matches!(self.view, View::Profile(_)) { std::mem::take(&mut self.back) } else { View::List };
                    Task::none()
                }
                _ => Task::none(),
            },
        }
    }

    /// Test commands (`players <cmd>`): `bookmark <row>` (the page's row), `deletelist` (the delete
    /// dialog of the active shortlist), `pagesize <n|all>`, `name <n>` (compare: open the nth
    /// compared player's panel).
    pub fn automation(&self, arg: &str, ctx: &Ctx) -> Option<Message> {
        let (verb, rest) = arg.split_once(' ').unwrap_or((arg, ""));
        match verb {
            "bookmark" => self.list.row_index(ctx, rest.parse().ok()?).map(|i| Message::List(list::Message::Bookmark(i))),
            "deletelist" => Some(Message::List(list::Message::Shortlist(shortlists::Message::Delete))),
            "pagesize" => {
                let size = if rest == "all" { staff_pager::PageSize::All } else { staff_pager::PageSize::Rows(rest.parse().ok()?) };
                Some(Message::List(list::Message::Pager(staff_pager::Msg::Size(size))))
            }
            "name" => self.compare.selected_id(rest.parse().ok()?).map(|id| Message::Compare(compare::Message::Open(id))),
            _ => None,
        }
    }

    pub fn datasets_changed(&mut self, ctx: &Ctx) -> Task<Message> {
        if matches!(&self.view, View::Profile(id) if find_player(ctx, id).is_none()) {
            self.view = View::List;
        }
        self.compare.panel.datasets_changed(ctx);
        self.list.datasets_changed(ctx).map(Message::List)
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        match &self.view {
            View::List => self.list.view(ctx).map(Message::List),
            View::Profile(id) => self.profile.view(ctx, find_player(ctx, id)).map(Message::Profile),
            View::Compare => self.compare.view(ctx).map(Message::Compare),
        }
    }
}

/// A player of the scan in use: the player list first, then the squad (PlayerPanelProvider's `find`).
pub fn find_player<'a>(ctx: &'a Ctx, id: &str) -> Option<&'a scoutreporter_core::Player> {
    ctx.data.players.by_id(id).or_else(|| ctx.data.squad.as_ref().and_then(|s| s.by_id(id)))
}

// ---------- number formats the i18n module has no option for ----------

/// `formatNumber(v, { style: "percent", maximumFractionDigits: 0 })`.
pub fn pct(tr: &Tr, v: f64) -> String {
    format_number(tr.locale(), v, NumberOptions::percent())
}

/// `formatNumber(v, { signDisplay: "exceptZero", ...fixed digits })`: "+1.2", "-0.4", "0.0".
pub fn signed(tr: &Tr, v: f64, digits: u8) -> String {
    let scale = 10f64.powi(digits as i32);
    if (v.abs() * scale).round() == 0.0 {
        return tr.fixed(0.0, digits);
    }
    if v < 0.0 {
        return tr.fixed(v, digits);
    }
    // The language's minus sign (with any direction mark) turned into a plus.
    tr.fixed(-v, digits).replacen(['-', '\u{2212}'], "+", 1)
}

/// An amount in the scan's currency, FM-style ("€2.5M"), with the language's decimal separator.
pub fn money(tr: &Tr, amount: f64, currency: &str) -> String {
    scoutreporter_core::best_xi::money::format_money(amount, currency, Some(tr.locale().intl_tag()))
}

/// The grade stamp's title ("Score: grade A- (14.2 on the 1-20 scale)").
pub fn grade_title(ctx: &Ctx, label: &str, score: f64) -> String {
    let g = scoutreporter_core::grades::grade_for(score);
    ctx.tr.f("common.grade.titleWithLabel", &[("label", s(label)), ("grade", s(g.grade)), ("score", s(ctx.tr.fixed(score, 1)))])
}

/// What "~" in front of a score means (EstimatedMark.tsx).
pub fn estimated_title(ctx: &Ctx, ranged: u16, unknown: u16) -> String {
    let n = |v: u16| crate::i18n::num(v);
    match (ranged > 0, unknown > 0) {
        (true, true) => ctx.tr.f("common.estimated.both", &[("ranged", n(ranged)), ("unknown", n(unknown))]),
        (true, false) => ctx.tr.f("common.estimated.ranged", &[("ranged", n(ranged))]),
        _ => ctx.tr.f("common.estimated.unknown", &[("unknown", n(unknown))]),
    }
}

/// A muted rich paragraph whose `<link>` sends `link`.
pub fn rich_link<'a, M: Clone + 'static>(ctx: &Ctx, parts: Vec<Part>, link: M, size: f32) -> Element<'a, M> {
    crate::widgets::rich::muted(parts, vec![("link", link)], ctx.colors(), size, ctx.dir)
}

/// A player name that reads as text and turns accent on hover (PlayerLink).
pub fn link_ink(t: &iced::Theme, status: iced::widget::button::Status) -> iced::widget::button::Style {
    let c = crate::theme::colors(t);
    let hovered = matches!(status, iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed);
    iced::widget::button::Style { text_color: if hovered { c.accent } else { c.ink }, ..Default::default() }
}

/// Muted text that turns ink on hover (a `<summary>`).
pub fn link_muted(t: &iced::Theme, status: iced::widget::button::Status) -> iced::widget::button::Style {
    let c = crate::theme::colors(t);
    let hovered = matches!(status, iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed);
    iced::widget::button::Style { text_color: if hovered { c.ink } else { c.muted }, ..Default::default() }
}

/// Italic (Sofia Sans has no italic face here; the text engine slants it).
pub const ITALIC: iced::Font = iced::Font { style: iced::font::Style::Italic, ..crate::fonts::REGULAR };

/// [`ITALIC`] for text Sofia Sans covers (Latin, Greek, Cyrillic); the regular face otherwise. The
/// italic is synthetic, and font fallback finds no italic Arabic or CJK face, so that text would
/// draw as empty boxes.
pub fn italic_for(s: &str) -> iced::Font {
    if s.chars().all(|c| (c as u32) < 0x0530 || (0x1E00..=0x206F).contains(&(c as u32))) { ITALIC } else { crate::fonts::REGULAR }
}

/// A fee as the source gives it (FeeText.tsx): "Free agent", "Unknown" (never 0), or FM's range.
pub fn fee_cell<'a, M: 'a>(ctx: &Ctx, fee: scoutreporter_core::scouting::fee::FeeStatus, range: Option<&str>) -> Element<'a, M> {
    use iced::widget::text;
    use scoutreporter_core::scouting::fee::FeeStatus;
    let tr = &ctx.tr;
    let t = |s: String| text(s).size(crate::theme::SMALL).wrapping(text::Wrapping::None);
    match fee {
        FeeStatus::Free => t(tr.t("scouting.fee.free")).font(crate::fonts::SEMIBOLD).style(crate::theme::positive_text).into(),
        FeeStatus::Unknown => {
            let label = tr.t("scouting.fee.unknown");
            let font = italic_for(&label);
            t(label).font(font).style(crate::theme::muted).into()
        }
        _ => t(range.unwrap_or_default().to_string()).style(crate::theme::muted).into(),
    }
}

#[cfg(test)]
mod italic_tests {
    use super::*;

    #[test]
    fn italic_only_where_sofia_sans_has_the_letters() {
        assert_eq!(italic_for("Unknown"), ITALIC);
        assert_eq!(italic_for("Inconnu \u{2013} é"), ITALIC);
        assert_eq!(italic_for("Неизвестно"), ITALIC);
        assert_eq!(italic_for("غير معروف"), crate::fonts::REGULAR);
        assert_eq!(italic_for("未知"), crate::fonts::REGULAR);
    }
}
