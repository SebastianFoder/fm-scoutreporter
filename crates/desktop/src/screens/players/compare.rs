//! Compare players (ComparePageClient.tsx, CompareClient.tsx): pick players and compare their role
//! score, fit, cost and attributes side by side, with gold, silver and bronze per row. A query's
//! `ids` preselect; a search from a squad slot (slot, role, ref) scores on that role and puts the
//! starter first.

use std::cell::RefCell;
use std::sync::Arc;

use iced::widget::{button, checkbox, column, container, responsive, scrollable, text, text_input};
use iced::{Alignment, Element, Length, Theme};
use scoutreporter_core::best_xi::formations::slot_label;
use scoutreporter_core::best_xi::money::Valuation;
use scoutreporter_core::position_slots::parse_position_slots;
use scoutreporter_core::scoring::{CompiledWeights, scale_score};
use scoutreporter_core::scouting::fee::{FeeStatus, fee_amount, fee_status, weekly_wage};
use scoutreporter_core::url_params::UrlParams;
use scoutreporter_core::{AttributeKey, Player};

use super::list::search_scoring;
use super::model::CONTEXT_PARAMS;
use super::panel::{self as side, Scoring};
use super::{fee_cell, signed};
use crate::ctx::Ctx;
use crate::fonts;
use crate::i18n::{num, s};
use crate::icons::{self, Icon};
use crate::screens::Action;
use crate::theme::{self, alpha, colors};
use crate::widgets::button::{self as btn, Size};
use crate::widgets::{self, panel};

const FALLBACK_KEYS: [AttributeKey; 3] = [AttributeKey::Finishing, AttributeKey::OffTheBall, AttributeKey::Pace];
const PAGE_SIZE: usize = 50;
/// The player picker's width.
const PICKER_W: f32 = 320.0;
/// The comparison's least label and player column widths.
const LABEL_W: f32 = 200.0;
const COL_W: f32 = 150.0;

type FilterCache = ((u64, String), Arc<Vec<usize>>);

#[derive(Default)]
pub struct State {
    selected: Vec<String>,
    /// slot, role, ref.
    context: UrlParams,
    differences_only: bool,
    query: String,
    page: usize,
    /// (generation, query) and the matching pool positions.
    cache: RefCell<Option<FilterCache>>,
    /// The player side panel (a click on a player's name).
    pub panel: side::Panel,
}

#[derive(Clone, Debug)]
pub enum Message {
    Query(String),
    Toggle(String),
    Clear,
    SelectFirst,
    Page(usize),
    Differences(bool),
    /// Show a player in the side panel.
    Open(String),
    Panel(side::Message),
    /// Back to the list (handled by the Players screen).
    Back,
}

/// The players to choose from: the scan's, plus (from Squad: Find targets) the starter when only the
/// squad has them, first.
struct Pool<'a> {
    players: &'a [Player],
    extra: Option<&'a Player>,
}

impl<'a> Pool<'a> {
    fn new(ctx: &'a Ctx, context: &UrlParams) -> Pool<'a> {
        let players = &ctx.data.players.players;
        let extra = context
            .get("ref")
            .filter(|r| !r.is_empty())
            .and_then(|id| ctx.data.squad.as_ref().and_then(|s| s.by_id(id)))
            .filter(|inc| !players.iter().any(|p| p.raw.unique_id == inc.raw.unique_id));
        Pool { players, extra }
    }

    fn len(&self) -> usize {
        usize::from(self.extra.is_some()) + self.players.len()
    }

    fn get(&self, n: usize) -> &'a Player {
        match (self.extra, n) {
            (Some(p), 0) => p,
            (Some(_), n) => &self.players[n - 1],
            (None, n) => &self.players[n],
        }
    }

    /// The last player with the ID, as a Map built from the list finds.
    fn find(&self, id: &str) -> Option<&'a Player> {
        self.players.iter().rev().find(|p| p.raw.unique_id == id).or(self.extra.filter(|p| p.raw.unique_id == id))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Medal {
    Gold,
    Silver,
    Bronze,
}

/// Gold, silver and bronze for the three highest distinct values (ties share a medal).
fn medals(values: &[f64]) -> Vec<Option<Medal>> {
    let mut sorted: Vec<f64> = values.to_vec();
    sorted.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    let mut distinct: Vec<f64> = Vec::new();
    for v in sorted {
        if !distinct.contains(&v) {
            distinct.push(v);
        }
        if distinct.len() >= 3 {
            break;
        }
    }
    let order = [Medal::Gold, Medal::Silver, Medal::Bronze];
    values.iter().map(|v| distinct.iter().position(|d| d == v).map(|i| order[i])).collect()
}

fn medal_value<'a, M: 'a>(medal: Option<Medal>, value: String, bold: bool) -> Element<'a, M> {
    let t = text(value).size(theme::SM).font(if bold || medal.is_some() { fonts::BOLD } else { fonts::REGULAR }).style(move |th: &Theme| {
        let c = colors(th);
        iced::widget::text::Style {
            color: Some(match medal {
                Some(Medal::Gold) => c.gold.ink,
                Some(Medal::Silver) => c.silver.ink,
                Some(Medal::Bronze) => c.bronze.ink,
                None => c.ink,
            }),
        }
    });
    container(t)
        .padding([2, 6])
        .width(Length::Shrink)
        .align_x(iced::alignment::Horizontal::Right)
        .style(move |th: &Theme| {
            let c = colors(th);
            let bg = match medal {
                Some(Medal::Gold) => Some(c.gold.fill),
                Some(Medal::Silver) => Some(c.silver.fill),
                Some(Medal::Bronze) => Some(c.bronze.fill),
                None => None,
            };
            container::Style { background: bg.map(Into::into), border: iced::border::rounded(3), ..Default::default() }
        })
        .into()
}

impl State {
    /// Start a new selection from a compare query (`ids=1,2&slot=..&role=..&ref=..`).
    pub fn start(&mut self, query: &str) {
        let p = UrlParams::parse(query.trim_start_matches('?'));
        self.selected = p.get("ids").unwrap_or("").split(',').filter(|s| !s.is_empty()).map(str::to_string).collect();
        self.context = UrlParams::new();
        for k in CONTEXT_PARAMS {
            if let Some(v) = p.get(k).filter(|v| !v.is_empty()) {
                self.context.set(k, v);
            }
        }
        self.differences_only = false;
        self.query.clear();
        self.page = 1;
        self.panel.close();
    }

    /// The `n`th player picked (test automation).
    pub fn selected_id(&self, n: usize) -> Option<String> {
        self.selected.get(n).cloned()
    }

    fn filtered(&self, ctx: &Ctx, pool: &Pool) -> Arc<Vec<usize>> {
        let key = (ctx.data.generation, self.query.trim().to_lowercase());
        let mut cache = self.cache.borrow_mut();
        if let Some((k, v)) = cache.as_ref()
            && *k == key
        {
            return v.clone();
        }
        let q = &key.1;
        let list: Vec<usize> = (0..pool.len())
            .filter(|&n| {
                if q.is_empty() {
                    return true;
                }
                let p = &pool.get(n).raw;
                p.player.to_lowercase().contains(q.as_str()) || p.position.to_lowercase().contains(q.as_str()) || p.unique_id.contains(q.as_str())
            })
            .collect();
        let list = Arc::new(list);
        *cache = Some((key, list.clone()));
        list
    }

    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        match msg {
            Message::Query(q) => {
                self.query = q;
                self.page = 1;
            }
            Message::Toggle(id) => match self.selected.iter().position(|x| *x == id) {
                Some(i) => {
                    self.selected.remove(i);
                }
                None => self.selected.push(id),
            },
            Message::Clear => self.selected.clear(),
            Message::SelectFirst => {
                let pool = Pool::new(ctx, &self.context);
                let list = self.filtered(ctx, &pool);
                self.selected = list.iter().take(10).map(|&n| pool.get(n).raw.unique_id.clone()).collect();
            }
            Message::Page(p) => self.page = p.max(1),
            Message::Differences(on) => self.differences_only = on,
            Message::Open(id) => return Action::task(self.panel.open(id, Scoring::Profile)),
            Message::Panel(m) => return self.panel.update(m).map(Message::Panel),
            Message::Back => {}
        }
        Action::none()
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let screen: Element<'a, Message> = responsive(move |size| self.page(ctx, size.width)).into();
        self.panel.view(ctx, screen, Message::Panel)
    }

    /// The page for a window `width` wide.
    fn page<'a>(&'a self, ctx: &'a Ctx, width: f32) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let pool = Pool::new(ctx, &self.context);
        let filtered = self.filtered(ctx, &pool);

        let back_icon: Element<'a, Message> = icons::directed(Icon::ArrowLeft, 16.0, dir).style(icons::muted).into();
        let back = button(dir.row([back_icon, widgets::small(tr.t("fm.terms.players")).size(theme::SM).into()]).spacing(4).align_y(Alignment::Center))
            .padding(0)
            .style(theme::button_link)
            .on_press(Message::Back);
        let aside = btn::group(
            vec![
                btn::ghost(tr.t("players.compare.clearSelection"), Size::Md).on_press_maybe((!self.selected.is_empty()).then_some(Message::Clear)).into(),
                btn::outline(tr.f("players.compare.selectFirst", &[("count", num(10))]), Size::Md).on_press_maybe((!filtered.is_empty()).then_some(Message::SelectFirst)).into(),
            ],
            dir,
        );
        let header = widgets::page_header(tr.t("players.compare.title"), Some(widgets::para_muted(tr.t("players.compare.intro"), dir).size(theme::TEXT).into()), Some(aside), dir);

        let picker = self.picker(ctx, &pool, &filtered);
        let mut right: Vec<Element<'a, Message>> = Vec::new();
        let selected: Vec<&Player> = {
            let ref_id = self.context.get("ref").filter(|r| !r.is_empty());
            let ids: Vec<&String> = match ref_id {
                Some(r) if self.selected.iter().any(|i| i == r) => {
                    let first = self.selected.iter().find(|i| *i == r);
                    first.into_iter().chain(self.selected.iter().filter(|i| *i != r)).collect()
                }
                _ => self.selected.iter().collect(),
            };
            ids.into_iter().filter_map(|id| pool.find(id)).collect()
        };
        if !self.selected.is_empty() {
            let chips = selected.iter().map(|p| {
                let x: Element<'a, Message> = icons::icon(Icon::X, 14.0).style(icons::muted).into();
                button(dir.row([text(p.raw.player.clone()).size(theme::SMALL).font(fonts::SEMIBOLD).into(), x]).spacing(6).align_y(Alignment::Center))
                    .padding(dir.pad(4.0, 6.0, 4.0, 10.0))
                    .style(theme::button_outline)
                    .on_press(Message::Toggle(p.raw.unique_id.clone()))
                    .into()
            });
            right.push(super::fm27::wrap_row(chips.collect(), dir));
        }
        if !selected.is_empty() {
            // The page's content width, less the picker, the gap and the panel's border.
            let room = (width - 40.0).min(1280.0) - PICKER_W - 20.0 - 2.0;
            right.push(self.comparison(ctx, &selected, room));
        }
        let missing = self.selected.iter().filter(|id| pool.find(id).is_none()).count();
        if missing > 0 {
            right.push(widgets::para_muted(tr.f("scouting.compare.missing", &[("count", num(missing as f64))]), dir).into());
        }
        if selected.is_empty() {
            right.push(
                container(widgets::small(tr.t("players.compare.empty")).size(theme::SM))
                    .padding(32)
                    .width(Length::Fill)
                    .center_x(Length::Fill)
                    .style(|t: &Theme| container::Style { border: iced::Border { color: colors(t).line, width: 1.0, radius: theme::RADIUS.into() }, ..Default::default() })
                    .into(),
            );
        }
        let grid = dir.row([container(picker).width(PICKER_W).into(), column(right).spacing(12).width(Length::Fill).into()]).spacing(20).align_y(Alignment::Start);
        widgets::page(column![container(back).width(Length::Fill).align_x(dir.start()), header, grid].spacing(16), 1280.0)
    }

    fn picker<'a>(&'a self, ctx: &'a Ctx, pool: &Pool<'a>, filtered: &[usize]) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let count = filtered.len().div_ceil(PAGE_SIZE).max(1);
        let page = self.page.clamp(1, count);
        let head = dir
            .row([
                widgets::section_title(tr.t("fm.terms.players")).width(Length::Fill).align_x(dir.text_start()).into(),
                widgets::small(tr.f("players.selectedCount", &[("count", num(self.selected.len() as f64))])).into(),
            ])
            .align_y(Alignment::Center);
        let search_icon: Element<'a, Message> = icons::icon(Icon::Search, 16.0).style(icons::muted).into();
        let input = text_input(&tr.t("players.compare.searchPlaceholder"), &self.query).on_input(Message::Query).size(theme::SM).padding([7, 8]).style(theme::field);
        let search = dir.row([search_icon, input.into()]).spacing(6).align_y(Alignment::Center);
        let rows: Vec<Element<'a, Message>> = filtered
            .iter()
            .skip((page - 1) * PAGE_SIZE)
            .take(PAGE_SIZE)
            .map(|&n| {
                let p = &pool.get(n).raw;
                let id = p.unique_id.clone();
                let on = self.selected.contains(&id);
                let cb: Element<'a, Message> = checkbox(on).size(16).style(theme::check).on_toggle({
                    let id = id.clone();
                    move |_| Message::Toggle(id.clone())
                })
                .into();
                let info = column![
                    text(p.player.clone()).size(theme::SM).font(fonts::SEMIBOLD).wrapping(text::Wrapping::None),
                    text(format!("{} · {}", p.position, p.unique_id)).size(theme::TINY).style(theme::muted).wrapping(text::Wrapping::None),
                ]
                .width(Length::Fill)
                .align_x(dir.start())
                .clip(true);
                button(dir.row([cb, info.into()]).spacing(12).align_y(Alignment::Center))
                    .width(Length::Fill)
                    .padding([8, 12])
                    .style(move |t: &Theme, st| {
                        let c = colors(t);
                        let hovered = matches!(st, button::Status::Hovered | button::Status::Pressed);
                        let bg = if on { Some(alpha(c.series1, 0.12)) } else if hovered { Some(alpha(c.series1, 0.06)) } else { None };
                        button::Style { background: bg.map(Into::into), text_color: c.ink, ..Default::default() }
                    })
                    .on_press(Message::Toggle(id))
                    .into()
            })
            .collect();
        let list: Element<'a, Message> = if rows.is_empty() {
            container(widgets::small(tr.t("players.compare.noMatch")).size(theme::SM)).padding([24, 12]).center_x(Length::Fill).into()
        } else {
            scrollable(column(rows)).style(theme::scrollbars).height(560).into()
        };
        let mut col: Vec<Element<'a, Message>> = vec![container(column![head, search].spacing(8)).padding(12).into(), widgets::hr().into(), list];
        if !filtered.is_empty() {
            let n = filtered.len();
            let pager = dir
                .row([
                    widgets::small(tr.f("players.compare.range", &[("from", num(((page - 1) * PAGE_SIZE + 1) as f64)), ("to", num((page * PAGE_SIZE).min(n) as f64)), ("total", num(n as f64))]))
                        .size(theme::TINY)
                        .width(Length::Fill)
                        .into(),
                    btn::outline(tr.t("players.compare.prev"), Size::Sm).on_press_maybe((page > 1).then(|| Message::Page(page - 1))).into(),
                    text(format!("{page} / {count}")).size(theme::TINY).font(fonts::SEMIBOLD).into(),
                    btn::outline(tr.t("players.compare.next"), Size::Sm).on_press_maybe((page < count).then(|| Message::Page(page + 1))).into(),
                ])
                .spacing(6)
                .align_y(Alignment::Center);
            col.push(widgets::hr().into());
            col.push(container(pager).padding([8, 12]).into());
        }
        panel(column(col)).into()
    }

    /// The comparison table, filling `room` px when the players fit in it.
    fn comparison<'a>(&'a self, ctx: &'a Ctx, selected: &[&'a Player], room: f32) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let (slot, role, scoring) = search_scoring(ctx, &self.context);
        let w = CompiledWeights::new(&scoring.weights, scoring.emphasis);
        let scored: Vec<(&Player, f64)> = selected.iter().map(|p| (*p, w.average(&p.raw.attrs))).collect();
        let ref_id = self.context.get("ref").filter(|r| !r.is_empty()).and_then(|r| scored.iter().find(|(p, _)| p.raw.unique_id == r).map(|(p, _)| p.raw.unique_id.clone()));
        let ref_avg = ref_id.as_ref().and_then(|r| scored.iter().find(|(p, _)| &p.raw.unique_id == r).map(|(_, a)| *a));

        // With a role from Squad, the attributes it weighs most; else the highlighted columns.
        let role_keys: Option<Vec<AttributeKey>> = role.as_ref().map(|r| {
            let mut ws: Vec<(AttributeKey, f64)> = r.weights.iter().filter(|(_, w)| *w > 0.0).collect();
            ws.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            ws.into_iter().take(10).map(|(k, _)| k).collect()
        });
        let keys: Vec<AttributeKey> = role_keys.clone().unwrap_or_else(|| if ctx.highlighted().is_empty() { FALLBACK_KEYS.to_vec() } else { ctx.highlighted().to_vec() });

        type Cell<'a> = (Element<'a, Message>, String);
        let unknown = || -> Element<'a, Message> {
            let label = tr.t("scouting.compare.unknown");
            let font = super::italic_for(&label);
            text(label).size(theme::SMALL).font(font).style(theme::muted).into()
        };
        let mut info: Vec<(String, Vec<Cell<'a>>)> = Vec::new();
        if let Some(ra) = ref_avg {
            info.push((
                tr.t("scouting.compare.vsStarter"),
                scored
                    .iter()
                    .map(|(p, avg)| {
                        if Some(&p.raw.unique_id) == ref_id.as_ref() {
                            (text(tr.t("scouting.compare.starter").to_uppercase()).size(theme::TINY).font(fonts::SEMIBOLD).style(theme::muted).into(), "ref".to_string())
                        } else {
                            let d = avg - ra;
                            let good = d > 0.0;
                            (
                                text(signed(tr, d, 1)).size(theme::SM).font(if good { fonts::SEMIBOLD } else { fonts::REGULAR }).style(if good { theme::positive_text } else { theme::muted }).into(),
                                format!("{d:.1}"),
                            )
                        }
                    })
                    .collect(),
            ));
        }
        if let Some(slot) = slot {
            info.push((
                tr.f("scouting.compare.naturalAt", &[("slot", s(slot_label(slot)))]),
                scored
                    .iter()
                    .map(|(p, _)| {
                        let ok = parse_position_slots(&p.raw.position).contains(&slot);
                        let node: Element<'a, Message> =
                            if ok { text(tr.t("scouting.compare.yes")).size(theme::SM).into() } else { text(tr.t("scouting.compare.no")).size(theme::SM).font(fonts::SEMIBOLD).style(theme::red_text).into() };
                        (node, ok.to_string())
                    })
                    .collect(),
            ));
        }
        info.push((
            tr.t("fm.terms.value"),
            scored
                .iter()
                .map(|(p, _)| {
                    let fee = fee_status(&p.raw);
                    let cmp = match fee_amount(fee, Valuation::Mid) {
                        Some(a) => a.to_string(),
                        None => match fee {
                            FeeStatus::Unknown => "unknown".into(),
                            FeeStatus::NotForSale => "notForSale".into(),
                            _ => String::new(),
                        },
                    };
                    (fee_cell(ctx, fee, p.raw.transfer_value_range.as_deref()), cmp)
                })
                .collect(),
        ));
        info.push((
            tr.t("fm.terms.wage"),
            scored
                .iter()
                .map(|(p, _)| {
                    let node = match p.raw.wage.clone().filter(|w| !w.is_empty()) {
                        Some(w) => text(w).size(theme::SMALL).into(),
                        None => unknown(),
                    };
                    (node, format!("{:?}", weekly_wage(&p.raw)))
                })
                .collect(),
        ));
        info.push((
            tr.t("scouting.compare.contract"),
            scored
                .iter()
                .map(|(p, _)| {
                    let e = p.raw.expires.clone();
                    let node = if !e.is_empty() && e != "N/A" { text(e.clone()).size(theme::SMALL).into() } else { unknown() };
                    (node, e)
                })
                .collect(),
        ));
        info.push((tr.t("fm.terms.age"), scored.iter().map(|(p, _)| (text(p.raw.age.to_string()).size(theme::SM).into(), p.raw.age.to_string())).collect()));

        let diff = self.differences_only && scored.len() > 1;
        let all_same = |v: &[String]| v.iter().all(|x| *x == v[0]);
        let info_total = info.len();
        let shown_info: Vec<(String, Vec<Cell<'a>>)> = info.into_iter().filter(|(_, cells)| !diff || !all_same(&cells.iter().map(|c| c.1.clone()).collect::<Vec<_>>())).collect();
        let shown_keys: Vec<AttributeKey> = keys.iter().copied().filter(|&k| !diff || !all_same(&scored.iter().map(|(p, _)| p.raw.attrs[k].to_string()).collect::<Vec<_>>())).collect();
        let hidden = info_total - shown_info.len() + keys.len() - shown_keys.len();

        // At least 200 px for the labels and 150 per player; room to spare is shared out evenly (the
        // website's table fills its panel).
        let least = LABEL_W + COL_W * scored.len() as f32;
        let extra = ((room - least) / (scored.len() + 1) as f32).max(0.0).floor();
        let (label_w, col_w) = (LABEL_W + extra, COL_W + extra);
        let label_cell = |el: Element<'a, Message>| -> Element<'a, Message> { container(el).width(label_w).padding([8, 12]).align_x(dir.start()).into() };
        let value_cell = |el: Element<'a, Message>| -> Element<'a, Message> { container(el).width(col_w).padding([8, 12]).align_x(dir.end()).into() };
        let line = |cells: Vec<Element<'a, Message>>| -> Element<'a, Message> { column![dir.row(cells).align_y(Alignment::Center), widgets::hr()].into() };

        let mut table: Vec<Element<'a, Message>> = Vec::new();
        let mut head = vec![label_cell(text(tr.t("players.compare.metric")).size(theme::TINY).font(fonts::SEMIBOLD).style(theme::muted).into())];
        for (p, _) in &scored {
            let mut c = vec![
                button(text(p.raw.player.clone()).size(theme::SM).font(fonts::SEMIBOLD).align_x(dir.text_end()))
                    .padding(0)
                    .style(super::link_ink)
                    .on_press(Message::Open(p.raw.unique_id.clone()))
                    .into(),
                text(p.raw.position.clone()).size(theme::TINY).style(theme::muted).into(),
            ];
            if Some(&p.raw.unique_id) == ref_id.as_ref() {
                c.push(
                    container(text(tr.t("scouting.compare.starter").to_uppercase()).size(11).font(fonts::SEMIBOLD))
                        .padding([0, 6])
                        .style(|t: &Theme| container::Style { background: Some(alpha(colors(t).series1, 0.15).into()), border: iced::border::rounded(3), ..Default::default() })
                        .into(),
                );
            }
            head.push(value_cell(column(c).spacing(2).align_x(dir.end()).into()));
        }
        table.push(container(line(head)).style(theme::table_header).into());

        let score_values: Vec<f64> = scored.iter().map(|(_, avg)| scale_score(*avg)).collect();
        let mut row = vec![label_cell(text(tr.t("scouting.compare.roleScore")).size(theme::SM).font(fonts::SEMIBOLD).into())];
        for (v, m) in score_values.iter().zip(medals(&score_values)) {
            row.push(value_cell(medal_value(m, tr.fixed(*v, 2), true)));
        }
        table.push(line(row));
        for (label, cells) in shown_info {
            let mut row = vec![label_cell(text(label).size(theme::SM).font(fonts::SEMIBOLD).into())];
            row.extend(cells.into_iter().map(|(node, _)| value_cell(node)));
            table.push(line(row));
        }
        for k in shown_keys {
            let values: Vec<f64> = scored.iter().map(|(p, _)| p.raw.attrs[k] as f64).collect();
            let mut row = vec![label_cell(text(tr.attribute(k)).size(theme::SM).into())];
            for (v, m) in values.iter().zip(medals(&values)) {
                row.push(value_cell(medal_value(m, (*v as u8).to_string(), false)));
            }
            table.push(line(row));
        }
        let table = scrollable(column(table).width(label_w + col_w * scored.len() as f32))
            .direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(8).scroller_width(8)))
            .style(theme::scrollbars)
            .width(Length::Fill);

        let mut basis = tr.f("scouting.compare.basis", &[("profile", s(scoring.name.clone()))]);
        if role_keys.is_some() {
            basis.push(' ');
            basis.push_str(&tr.t("scouting.compare.roleAttributes"));
        }
        let title = widgets::rich::view(
            tr.parts("players.compare.comparisonTitle", &[("count", num(scored.len() as f64))]),
            vec![],
            ctx.colors(),
            theme::SECTION,
            dir,
        );
        let mut controls: Vec<Element<'a, Message>> = vec![dir
            .row([
                checkbox(self.differences_only).size(16).style(theme::check).on_toggle(Message::Differences).into(),
                text(tr.t("scouting.compare.differencesOnly")).size(theme::SM).into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center)
            .into()];
        if diff && hidden > 0 {
            controls.push(btn::link(tr.f("scouting.compare.showAll", &[("count", num(hidden as f64))])).on_press(Message::Differences(false)).into());
        }
        let top = dir
            .row([column![title, widgets::para_muted(basis, dir)].spacing(2).width(Length::Fill).into(), dir.row(controls).spacing(12).align_y(Alignment::Center).into()])
            .spacing(12)
            .align_y(Alignment::Center);
        let legend_item = |m: Medal, label: String| -> Element<'a, Message> {
            let sw = container(iced::widget::space()).width(12).height(12).style(move |t: &Theme| {
                let c = colors(t);
                let fill = match m {
                    Medal::Gold => c.gold.fill,
                    Medal::Silver => c.silver.fill,
                    Medal::Bronze => c.bronze.fill,
                };
                container::Style { background: Some(fill.into()), border: iced::border::rounded(2), ..Default::default() }
            });
            dir.row([sw.into(), widgets::small(label).size(theme::TINY).into()]).spacing(6).align_y(Alignment::Center).into()
        };
        let legend = dir
            .row([
                legend_item(Medal::Gold, tr.t("players.compare.best")),
                legend_item(Medal::Silver, tr.t("players.compare.medals.silver")),
                legend_item(Medal::Bronze, tr.t("players.compare.medals.bronze")),
            ])
            .spacing(16);
        panel(column![container(top).padding([12, 16]), widgets::hr(), table, container(legend).padding([8, 16])]).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn medals_share_ties() {
        let m = medals(&[12.0, 15.0, 15.0, 9.0, 8.0]);
        assert!(m == vec![Some(Medal::Silver), Some(Medal::Gold), Some(Medal::Gold), Some(Medal::Bronze), None]);
    }
}
