//! The dark app bar (SiteHeader.tsx) and the update banner under it (UpdateBanner.tsx).
//!
//! The bar keeps the language picker and Settings whatever the width and language: before anything
//! is cut, it gives up the player count, then the Settings label, then tightens the spacing, then
//! drops the name next to the logo and the scan group's radar, and last moves the tabs that do not
//! fit into a "more" menu. Widths are measured ([`widgets::text_width`]) and planned in [`plan`].

use iced::widget::text::Span;
use iced::widget::{button, column, container, responsive, rich_text, space, span, text};
use iced::{Alignment, Element, Length, Theme};
use scoutreporter_core::desktop::bridge::{InstallPhase, InstallProgress};
use scoutreporter_i18n::Locale;
use scoutreporter_reader::ScanScope;

use super::{App, Message};
use crate::i18n::{num, s};
use crate::icons::{self, Icon};
use crate::screens::{Request, Route};
use crate::store::keys;
use crate::theme;
use crate::widgets::button::{Kind, Size};
use crate::widgets::{self as w, dropdown, flag, focusable, text_width};
use crate::{fonts, screens};

/// A menu that opens from the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Language,
    /// The tabs that did not fit.
    Nav,
}

/// The website's page width (`max-w-7xl`), padding included.
pub const PAGE_MAX: f32 = 1280.0;
const BAR_H: f32 = 48.0;
/// Gap between the name, the tabs and the end group (`gap-1`), and inside the end group (`gap-1.5`).
const GAP: f32 = 4.0;
const END_GAP: f32 = 6.0;
const MARK: f32 = 24.0;
const BRAND_GAP: f32 = 8.0;
const BRAND_SIZE: f32 = 15.0;
/// The language button: padding, flag, gap, chevron, padding.
const LANG_W: f32 = 8.0 + flag::WIDTH + 4.0 + 14.0 + 8.0;
const GEAR: f32 = 16.0;
/// The radar's cell in the scan group.
const RADAR_W: f32 = 16.0 + 2.0 * 8.0;
/// The "more" button: padding, dots, gap, chevron, padding.
const MORE_W: f32 = 8.0 + 16.0 + 4.0 + 12.0 + 8.0;

/// What is measured before the bar is planned.
#[derive(Clone, Debug, Default)]
struct Widths {
    brand: f32,
    tabs: Vec<f32>,
    active: Option<usize>,
    scan: Vec<f32>,
    count: Option<f32>,
    settings: f32,
}

/// How the bar is laid out at one width.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Plan {
    pad: f32,
    brand_text: bool,
    brand_margin: f32,
    tab_pad: f32,
    /// Tabs shown before the "more" menu.
    tabs: usize,
    count: bool,
    settings_label: bool,
    scan_pad: f32,
    radar: bool,
}

impl Plan {
    fn full(tabs: usize, pad: f32) -> Plan {
        Plan { pad, brand_text: true, brand_margin: 20.0, tab_pad: 12.0, tabs, count: true, settings_label: true, scan_pad: 10.0, radar: true }
    }
}

/// Width of the "more" button: the dots, or the active tab's name when it is in the menu.
fn more_width(w: &Widths, p: &Plan) -> f32 {
    if p.tabs >= w.tabs.len() {
        return 0.0;
    }
    match w.active.filter(|&a| a >= p.tabs) {
        Some(a) => w.tabs[a] + 2.0 * p.tab_pad + 4.0 + 12.0,
        None => MORE_W,
    }
}

fn total(w: &Widths, p: &Plan) -> f32 {
    let brand = MARK + if p.brand_text { BRAND_GAP + w.brand } else { 0.0 } + p.brand_margin;
    let nav: f32 = w.tabs[..p.tabs].iter().map(|t| t + 2.0 * p.tab_pad).sum::<f32>() + more_width(w, p);
    let parts = w.scan.len() + usize::from(p.radar);
    let scan = 2.0 + if p.radar { RADAR_W } else { 0.0 } + w.scan.iter().map(|t| t + 2.0 * p.scan_pad).sum::<f32>() + parts.saturating_sub(1) as f32;
    let count = match (p.count, w.count) {
        (true, Some(c)) => END_GAP + c,
        _ => 0.0,
    };
    let settings = 16.0 + GEAR + if p.settings_label { 6.0 + w.settings } else { 0.0 };
    brand + GAP + nav + GAP + scan + count + END_GAP + LANG_W + END_GAP + settings
}

/// The bar's layout for a window `width` wide: everything that fits, giving things up in order.
fn plan(width: f32, w: &Widths) -> Plan {
    let pad = if width < 640.0 { 12.0 } else { 20.0 };
    let avail = width.min(PAGE_MAX) - 2.0 * pad;
    let mut p = Plan::full(w.tabs.len(), pad);
    // The website hides the count below 768 px (`md:inline`).
    p.count = width >= 768.0;
    let steps: [fn(&mut Plan); 5] = [
        |p| p.count = false,
        |p| p.settings_label = false,
        |p| {
            p.tab_pad = 8.0;
            p.scan_pad = 7.0;
            p.brand_margin = 12.0;
        },
        |p| p.brand_text = false,
        |p| p.radar = false,
    ];
    for step in steps {
        if total(w, &p) <= avail {
            return p;
        }
        step(&mut p);
    }
    while p.tabs > 0 && total(w, &p) > avail {
        p.tabs -= 1;
    }
    p
}

/// The scan group's labels: the three scopes, or the progress while a scan runs.
fn scan_labels(app: &App) -> Vec<(Option<ScanScope>, String, String)> {
    let tr = &app.ctx.tr;
    if app.ctx.scan.running {
        let share = app.ctx.scan.progress.as_ref().map_or(0.0, |p| (p.progress * 100.0).round() / 100.0);
        return vec![(None, tr.f("desktop.scanButton.scanning", &[("progress", num(share))]), String::new())];
    }
    [
        (ScanScope::Search, "desktop.scanButton.search", "desktop.scanButton.searchTitle"),
        (ScanScope::Club, "desktop.scanButton.club", "desktop.scanButton.clubTitle"),
        (ScanScope::Full, "desktop.scanButton.save", "desktop.scanButton.saveTitle"),
    ]
    .into_iter()
    .map(|(scope, key, title)| (Some(scope), tr.t(key), tr.t(title)))
    .collect()
}

/// `text-on-chrome/80`, full on hover: the language and Settings buttons.
fn quiet(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |t, status| {
        let c = theme::colors(t);
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: (hovered || active).then(|| theme::alpha(c.on_chrome, if active { 0.15 } else { 0.1 }).into()),
            text_color: if hovered || active { c.on_chrome } else { theme::alpha(c.on_chrome, 0.8) },
            border: iced::border::rounded(theme::RADIUS),
            ..Default::default()
        }
    }
}

/// A 1px divider in the scan group (`border-s`).
fn divider<'a>() -> Element<'a, Message> {
    container(space()).width(1).height(Length::Fill).style(|t: &Theme| container::Style { background: Some(theme::alpha(theme::colors(t).on_chrome, 0.3).into()), ..Default::default() }).into()
}

impl App {
    pub(super) fn header(&self) -> Element<'_, Message> {
        let bar = responsive(move |size| self.header_bar(size.width));
        container(bar).height(BAR_H).width(Length::Fill).style(theme::chrome).into()
    }

    fn measure(&self, labels: &[(Option<ScanScope>, String, String)]) -> (Widths, Option<String>) {
        let ctx = &self.ctx;
        let tr = &ctx.tr;
        let count = ctx.data.players.len();
        let count_label = (count > 0).then(|| {
            let total = ctx.data.players.source.total.filter(|t| *t > count as u64);
            tr.f(
                "chrome.playerCount.scanned",
                &[
                    ("count", num(count as f64)),
                    ("shown", s(tr.int(count as f64))),
                    ("total", s(total.map(|t| tr.int(t as f64)).unwrap_or_default())),
                    ("hasTotal", s(if total.is_some() { "yes" } else { "no" })),
                ],
            )
        });
        let widths = Widths {
            brand: text_width("Scout Reporter", BRAND_SIZE, fonts::SEMIBOLD),
            tabs: Route::NAV.iter().map(|r| text_width(&tr.t(r.label_key()), theme::SM, fonts::SEMIBOLD)).collect(),
            active: Route::NAV.iter().position(|&r| r == self.route),
            scan: labels.iter().map(|(_, l, _)| text_width(l, theme::SMALL, fonts::SEMIBOLD)).collect(),
            count: count_label.as_deref().map(|l| text_width(l, theme::SMALL, fonts::REGULAR)),
            settings: text_width(&tr.t("settings.title"), theme::SMALL, fonts::MEDIUM),
        };
        (widths, count_label)
    }

    fn header_bar(&self, width: f32) -> Element<'_, Message> {
        let ctx = &self.ctx;
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let labels = scan_labels(self);
        let (widths, count_label) = self.measure(&labels);
        let p = plan(width, &widths);

        // The name: the mark, and "Scout Reporter" on one line.
        let mut brand_items: Vec<Element<'_, Message>> = vec![icons::brand_mark(MARK).into()];
        if p.brand_text {
            brand_items.push(text("Scout Reporter").size(BRAND_SIZE).font(fonts::SEMIBOLD).style(theme::on_chrome).wrapping(text::Wrapping::None).into());
        }
        let brand = container(dir.row(brand_items).spacing(BRAND_GAP).align_y(Alignment::Center)).padding(dir.pad_end(p.brand_margin)).center_y(Length::Fill);

        // Tabs, then the ones that did not fit in a menu.
        let tab = |r: Route, pad: f32| -> Element<'_, Message> {
            let active = self.route == r;
            let label = text(tr.t(r.label_key())).size(theme::SM).font(if active { fonts::SEMIBOLD } else { fonts::REGULAR }).wrapping(text::Wrapping::None);
            let underline = container(space()).height(2).width(Length::Fill).style(move |t: &Theme| container::Style { background: active.then(|| theme::colors(t).on_chrome.into()), ..Default::default() });
            let inner = column![container(label).center_y(Length::Fill).padding([0.0, pad]), underline].height(Length::Fill).width(Length::Shrink);
            let b = button(inner).padding(0).height(Length::Fill).style(theme::nav_tab(active)).on_press(Message::Go(r));
            focusable(b, Message::Go(r)).radius(0.0).into()
        };
        let mut tabs: Vec<Element<'_, Message>> = Route::NAV[..p.tabs].iter().map(|&r| tab(r, p.tab_pad)).collect();
        if p.tabs < Route::NAV.len() {
            tabs.push(self.more_menu(&Route::NAV[p.tabs..], p.tab_pad));
        }
        let nav = dir.row(tabs).height(Length::Fill);

        // The end group: scans, count, language, Settings.
        let mut end: Vec<Element<'_, Message>> = vec![self.scan_group(&labels, &p)];
        if let (true, Some(label)) = (p.count, count_label) {
            let count = text(label).size(theme::SMALL).style(theme::on_chrome_muted).wrapping(text::Wrapping::None);
            end.push(w::title_tip(count, tr.t("chrome.playerCount.title"), iced::widget::tooltip::Position::Bottom));
        }
        end.push(self.language_button());
        end.push(self.settings_button(p.settings_label));
        let end = dir.row(end).spacing(END_GAP).align_y(Alignment::Center);

        let bar = dir.row([brand.into(), nav.into(), space().width(Length::Fill).into(), end.into()]).spacing(GAP).height(BAR_H).align_y(Alignment::Center);
        let inner = container(bar).max_width(PAGE_MAX).width(Length::Fill).padding([0.0, p.pad]);
        container(inner).center_x(Length::Fill).into()
    }

    /// Scan search, Scan club and Scan save in one group with the radar in its own cell and a
    /// divider between the parts (ScanButton.tsx, `bar`); while a scan runs, its progress.
    fn scan_group(&self, labels: &[(Option<ScanScope>, String, String)], p: &Plan) -> Element<'_, Message> {
        let dir = self.ctx.dir;
        let h = 32.0;
        let mut items: Vec<Element<'_, Message>> = Vec::new();
        if p.radar {
            let cell = container(icons::icon(Icon::Radar, 16.0).style(icons::on_chrome)).padding([0, 8]).center_y(Length::Fixed(h)).style(|t: &Theme| container::Style {
                background: Some(theme::alpha(theme::colors(t).on_chrome, 0.1).into()),
                ..Default::default()
            });
            items.push(cell.into());
        }
        for (scope, label, title) in labels {
            if !items.is_empty() {
                items.push(divider());
            }
            let content = container(text(label.clone()).size(theme::SMALL).font(fonts::SEMIBOLD).wrapping(text::Wrapping::None)).center_y(Length::Fill);
            match scope {
                Some(scope) => {
                    let msg = Message::Request(Request::StartScan(*scope));
                    let b = button(content).height(h).padding([0.0, p.scan_pad]).style(theme::bar_button).on_press(msg.clone());
                    items.push(w::title_tip(focusable(b, msg).radius(0.0), title.clone(), iced::widget::tooltip::Position::Bottom));
                }
                None => items.push(container(content).height(h).padding([0.0, p.scan_pad]).into()),
            }
        }
        container(dir.row(items).align_y(Alignment::Center))
            .height(h)
            .clip(true)
            .style(|t: &Theme| {
                let c = theme::colors(t);
                container::Style {
                    border: iced::Border { color: theme::alpha(c.on_chrome, 0.3), width: 1.0, radius: theme::RADIUS.into() },
                    text_color: Some(c.on_chrome),
                    ..Default::default()
                }
            })
            .into()
    }

    /// The language: the flag and a chevron, opening the languages by their own names in three
    /// columns (LanguagePicker.tsx).
    fn language_button(&self) -> Element<'_, Message> {
        let ctx = &self.ctx;
        let dir = ctx.dir;
        let current = ctx.tr.locale();
        let open = self.menu == Some(Menu::Language);
        let face = dir
            .row([flag::flag(current.info().flag).into(), icons::icon(Icon::ChevronDown, 14.0).style(icons::on_chrome_soft).into()])
            .spacing(4)
            .align_y(Alignment::Center);
        let toggle = Message::Menu(if open { None } else { Some(Menu::Language) });
        let b = button(container(face).center_y(Length::Fill)).height(32).padding([0, 8]).style(quiet(open)).on_press(toggle.clone());
        let b = w::title_tip(focusable(b, toggle), ctx.tr.t("chrome.language.title"), iced::widget::tooltip::Position::Bottom);
        let menu: Element<'_, Message> = if open { self.language_menu() } else { space().into() };
        dropdown::drop_down(b, menu, open, Message::Menu(None)).at_end(true).rtl(dir.rtl).into()
    }

    fn language_menu(&self) -> Element<'_, Message> {
        let ctx = &self.ctx;
        let dir = ctx.dir;
        let current = ctx.tr.locale();
        let order = screens::settings::look::language_choices();
        let rows = order.len().div_ceil(3);
        let item = |l: Locale| -> Element<'_, Message> {
            let selected = l == current;
            let info = l.info();
            let name = w::ellipsis(info.short.unwrap_or(info.name)).size(theme::SM).font(if selected { fonts::SEMIBOLD } else { fonts::REGULAR }).width(Length::Fill).align_x(dir.start());
            let mut parts: Vec<Element<'_, Message>> = vec![flag::flag(info.flag).into(), name.into()];
            if selected {
                parts.push(icons::icon(Icon::Check, 16.0).style(icons::accent).into());
            }
            let b = button(dir.row(parts).spacing(10).align_y(Alignment::Center)).width(Length::Fill).padding([6, 10]).style(menu_item(selected)).on_press(Message::PickLanguage(l));
            let b = focusable(b, Message::PickLanguage(l)).radius(4.0);
            match info.short {
                Some(_) => w::title_tip(b, info.name, iced::widget::tooltip::Position::Bottom),
                None => b.into(),
            }
        };
        let columns: Vec<Element<'_, Message>> = order.chunks(rows).map(|chunk| column(chunk.iter().map(|c| item(c.0))).width(Length::Fill).into()).collect();
        let grid = dir.row(columns).spacing(4);
        container(grid).width(528).padding(6).style(theme::floating).into()
    }

    /// The tabs that did not fit, behind a button: three dots, or the current tab's name when it
    /// is one of them.
    fn more_menu(&self, routes: &'static [Route], pad: f32) -> Element<'_, Message> {
        let ctx = &self.ctx;
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let open = self.menu == Some(Menu::Nav);
        let active = routes.contains(&self.route);
        let face: Element<'_, Message> = if active {
            text(tr.t(self.route.label_key())).size(theme::SM).font(fonts::SEMIBOLD).wrapping(text::Wrapping::None).into()
        } else {
            icons::icon(Icon::Ellipsis, 16.0).style(icons::on_chrome_soft).into()
        };
        let face = dir.row([face, icons::icon(Icon::ChevronDown, 12.0).style(icons::on_chrome_soft).into()]).spacing(4).align_y(Alignment::Center);
        let underline = container(space()).height(2).width(Length::Fill).style(move |t: &Theme| container::Style { background: active.then(|| theme::colors(t).on_chrome.into()), ..Default::default() });
        let inner = column![container(face).center_y(Length::Fill).padding([0.0, pad]), underline].height(Length::Fill).width(Length::Shrink);
        let toggle = Message::Menu(if open { None } else { Some(Menu::Nav) });
        let b = focusable(button(inner).padding(0).height(Length::Fill).style(theme::nav_tab(active)).on_press(toggle.clone()), toggle).radius(0.0);
        let menu: Element<'_, Message> = if open {
            let items = routes.iter().map(|&r| {
                let selected = r == self.route;
                let label = text(tr.t(r.label_key())).size(theme::SM).font(if selected { fonts::SEMIBOLD } else { fonts::REGULAR }).wrapping(text::Wrapping::None);
                let b = button(container(label).width(Length::Fill).align_x(dir.start())).width(Length::Fill).padding([6, 10]).style(menu_item(selected)).on_press(Message::Go(r));
                focusable(b, Message::Go(r)).radius(4.0).into()
            });
            container(column(items).width(Length::Shrink)).padding(6).style(theme::floating).into()
        } else {
            space().into()
        };
        dropdown::drop_down(b, menu, open, Message::Menu(None)).rtl(dir.rtl).into()
    }

    /// The gear, with "Settings" next to it when there is room (SettingsButton).
    fn settings_button(&self, label: bool) -> Element<'_, Message> {
        let ctx = &self.ctx;
        let active = self.route == Route::Settings;
        let mut parts: Vec<Element<'_, Message>> = vec![icons::icon(Icon::Settings, GEAR).style(if active { icons::on_chrome } else { icons::on_chrome_soft }).into()];
        if label {
            parts.push(text(ctx.tr.t("settings.title")).size(theme::SMALL).font(fonts::MEDIUM).wrapping(text::Wrapping::None).into());
        }
        let b = button(container(ctx.dir.row(parts).spacing(6).align_y(Alignment::Center)).center_y(Length::Fill)).height(32).padding([0, 8]).style(quiet(active)).on_press(Message::Go(Route::Settings));
        let b = focusable(b, Message::Go(Route::Settings));
        if label { b.into() } else { w::title_tip(b, ctx.tr.t("settings.title"), iced::widget::tooltip::Position::Bottom) }
    }

    /// A bar under the header when a newer version is out (UpdateBanner.tsx), its content as wide
    /// as the page's.
    pub(super) fn update_banner(&self) -> Option<Element<'_, Message>> {
        let ctx = &self.ctx;
        let u = &ctx.update;
        let latest = u.latest.as_ref().filter(|_| u.available)?;
        if ctx.store.get(keys::UPDATE_DISMISSED) == Some(latest.version.as_str()) && u.install.is_none() {
            return None;
        }
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let c = ctx.colors();
        let message: Element<'_, Message> = match u.install {
            Some(InstallProgress { phase: InstallPhase::Starting, .. }) => w::para(tr.f("desktop.update.installing", &[("version", s(latest.version.clone()))]), dir).into(),
            Some(p) => w::para(tr.f("desktop.update.downloading", &[("version", s(latest.version.clone())), ("progress", num((p.progress * 100.0).round() / 100.0))]), dir).into(),
            None => {
                let spans: Vec<Span<'_, Message>> = vec![
                    span(tr.f("desktop.update.available", &[("version", s(latest.version.clone()))])).font(fonts::SEMIBOLD),
                    span(" "),
                    span(tr.f("desktop.update.availableDetail", &[("current", s(u.current.clone()))])).color(c.muted),
                ];
                let line = rich_text(spans).size(theme::SM).line_height(theme::LEADING).width(Length::Fill).align_x(dir.text_start());
                let mut col = column![line].width(Length::Fill);
                if let Some(e) = &u.error {
                    col = col.push(w::para(e.clone(), dir).style(theme::red_text));
                }
                col.into()
            }
        };
        let mut items = vec![message];
        if u.install.is_none() {
            let mut actions: Vec<Element<'_, Message>> = vec![
                w::button::with_icon(Icon::Download, tr.t("desktop.update.updateNow"), Kind::Primary, Size::Sm, dir).on_press(Message::Request(Request::InstallUpdate)).into(),
                w::button::link(tr.t("desktop.update.whatsNew")).on_press(Message::Request(Request::OpenUrl(latest.page_url.clone()))).into(),
            ];
            if u.error.is_some() {
                actions.push(w::button::link(tr.t("desktop.update.downloadYourself")).on_press(Message::Request(Request::OpenUrl(latest.download_url.clone()))).into());
            }
            actions.push(w::button::icon(Icon::X, Kind::Ghost, Size::Sm).on_press(Message::Request(Request::DismissUpdate(latest.version.clone()))).into());
            items.push(w::button::group(actions, dir));
        }
        let row = dir.row(items).spacing(16).align_y(Alignment::Center);
        let inner = container(row).max_width(PAGE_MAX).width(Length::Fill).padding([8, 20]);
        Some(column![container(inner).center_x(Length::Fill).style(theme::banner), w::hr()].into())
    }
}

/// A menu entry: `bg-accent/10` when it is the current one, a faint tint on hover.
fn menu_item(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |t, status| {
        let c = theme::colors(t);
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if selected {
            Some(theme::alpha(c.accent, 0.1))
        } else if hovered {
            Some(theme::alpha(c.ink, 0.05))
        } else {
            None
        };
        button::Style { background: bg.map(Into::into), text_color: c.ink, border: iced::border::rounded(4), ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widths() -> Widths {
        Widths {
            brand: 100.0,
            tabs: vec![40.0, 50.0, 45.0, 45.0, 40.0, 60.0, 50.0],
            active: Some(1),
            scan: vec![65.0, 55.0, 60.0],
            count: Some(120.0),
            settings: 50.0,
        }
    }

    #[test]
    fn a_wide_window_shows_everything() {
        let p = plan(1920.0, &widths());
        assert_eq!(p, Plan::full(7, 20.0));
    }

    #[test]
    fn the_count_and_labels_go_before_any_tab() {
        let w = widths();
        let full = total(&w, &Plan::full(7, 20.0));
        let p = plan(full + 40.0 - 1.0, &w);
        assert!(!p.count);
        assert_eq!(p.tabs, 7);
        assert!(p.brand_text);
    }

    #[test]
    fn a_narrow_window_keeps_language_and_settings_and_fits() {
        let mut w = widths();
        w.tabs = vec![60.0, 70.0, 80.0, 60.0, 90.0, 180.0, 90.0];
        w.scan = vec![120.0, 110.0, 130.0];
        for width in [700.0, 900.0, 1024.0, 1280.0] {
            let p = plan(width, &w);
            let avail = width.min(PAGE_MAX) - 2.0 * p.pad;
            assert!(total(&w, &p) <= avail || p.tabs == 0, "{width}: {p:?}");
        }
        let p = plan(1024.0, &w);
        assert!(p.tabs < 7, "some tabs move into the menu");
        assert!(!p.brand_text);
    }
}
