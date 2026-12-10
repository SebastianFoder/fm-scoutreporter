//! The Scans page (port of packages/ui/desktop/DesktopHomeClient.tsx and StoredScanRow.tsx): scan
//! FM, the scan's progress and outcome, the stored scans (use, load my club only, rename, star,
//! delete), the sample scan, and the about box. Also the scan button group used in the app bar.

use iced::widget::tooltip::Position;
use iced::widget::{Id, column, container, operation, progress_bar, text, text_input};
use iced::{Alignment, Element, Length, Theme};
use scoutreporter_core::desktop::bridge::{SNAPSHOT_NAME_MAX, ScanOutcome, ScanScope as InfoScope, SnapshotInfo, SnapshotLoadMode, SnapshotPatch};
use scoutreporter_reader::ScanScope;

use crate::ctx::Ctx;
use crate::fonts;
use crate::i18n::{Tr, num, s};
use crate::icons::{self, Icon};
use crate::screens::{Action, Request, Route};
use crate::theme;
use crate::widgets::button::{self, Kind, Size};
use crate::widgets::{self, notice, page, page_header, panel, rich};

#[derive(Debug, Default)]
pub struct State {
    /// The scan being renamed, and the name typed so far.
    rename: Option<(String, String)>,
    rename_input: Option<Id>,
}

#[derive(Clone, Debug)]
pub enum Message {
    Scan(ScanScope),
    Go(Route),
    LoadSample,
    OpenFolder,
    Use(String),
    UseClub(String),
    Delete(String),
    Star(String, bool),
    StartRename(String),
    RenameInput(String),
    RenameSave,
    RenameCancel,
    OpenUrl(&'static str),
}

/// The reader's error codes to keys in desktop.home.errors (anything else: "failed").
pub fn error_key(code: &str) -> &'static str {
    match code {
        "not-running" => "notRunning",
        "no-access" => "noAccess",
        "not-loaded" => "notLoaded",
        "nothing-found" => "nothingFound",
        "too-much-unread" => "tooMuchUnread",
        "no-search" => "noSearch",
        "no-club" => "noClub",
        "busy" => "busy",
        "missing-reader" => "missingReader",
        _ => "failed",
    }
}

impl State {
    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        match msg {
            Message::Scan(scope) => Action::request(Request::StartScan(scope)),
            Message::Go(r) => Action::request(Request::Navigate(r)),
            Message::LoadSample => Action::request(Request::LoadSample),
            Message::OpenFolder => Action::request(Request::OpenDataFolder),
            Message::Use(id) => Action::request(Request::LoadSnapshot { id, mode: SnapshotLoadMode::Scouting }),
            Message::UseClub(id) => Action::request(Request::LoadSnapshot { id, mode: SnapshotLoadMode::Club }),
            Message::Delete(id) => Action::request(Request::DeleteSnapshot(id)),
            Message::Star(id, on) => Action::request(Request::UpdateSnapshot(id, SnapshotPatch { name: None, favorite: Some(on) })),
            Message::StartRename(id) => {
                let current = ctx.snapshots.iter().find(|s| s.id == id).and_then(|s| s.name.clone()).unwrap_or_default();
                let input = Id::unique();
                self.rename = Some((id, current));
                self.rename_input = Some(input.clone());
                Action::task(operation::focus(input))
            }
            Message::RenameInput(v) => {
                if let Some((_, draft)) = &mut self.rename {
                    *draft = v.chars().take(SNAPSHOT_NAME_MAX).collect();
                }
                Action::none()
            }
            Message::RenameSave => {
                let Some((id, draft)) = self.rename.take() else { return Action::none() };
                let name = draft.trim().to_string();
                let old = ctx.snapshots.iter().find(|s| s.id == id).and_then(|s| s.name.clone()).unwrap_or_default();
                if name == old {
                    return Action::none();
                }
                let patch = SnapshotPatch { name: Some((!name.is_empty()).then_some(name)), favorite: None };
                Action::request(Request::UpdateSnapshot(id, patch))
            }
            Message::RenameCancel => {
                self.rename = None;
                Action::none()
            }
            Message::OpenUrl(u) => Action::request(Request::OpenUrl(u.to_string())),
        }
    }

    /// Escape cancels a rename.
    pub fn key(&self, key: &iced::keyboard::Key) -> Option<Message> {
        use iced::keyboard::{Key, key::Named};
        match key {
            Key::Named(Named::Escape) if self.rename.is_some() => Some(Message::RenameCancel),
            _ => None,
        }
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let c = ctx.colors();
        let mut col = column![].spacing(20).width(Length::Fill);

        let hotkey = if ctx.settings.hotkey { "on" } else { "off" };
        let intro = rich::muted(
            tr.parts("desktop.home.intro", &[("hotkey", s(hotkey))]),
            vec![("settings", Message::Go(Route::Settings))],
            c,
            theme::TEXT,
            dir,
        );
        col = col.push(page_header(tr.t("desktop.home.title"), Some(intro), Some(scan_button(ctx, Variant::Page, Message::Scan)), dir));

        if ctx.scan.running {
            let p = ctx.scan.progress.as_ref();
            let phase = p.map(|p| p.phase.clone()).unwrap_or_else(|| "memory".into());
            let share = p.map_or(0.0, |p| p.progress as f32);
            col = col.push(panel(
                column![
                    widgets::strong(tr.f("desktop.home.phase", &[("phase", s(phase))])).width(Length::Fill).align_x(dir.text_start()),
                    progress_bar(0.0..=1.0, share).girth(8).style(theme::progress),
                ]
                .spacing(8),
            )
            .padding([12, 16]));
        }

        match &ctx.scan.last {
            Some(ScanOutcome::Failed { code, message, .. }) if !ctx.scan.running => {
                let mut body = column![
                    widgets::para(tr.t(&format!("desktop.home.errors.{}", error_key(code))), dir).font(fonts::SEMIBOLD),
                    widgets::para_muted(message.clone(), dir).size(theme::SM),
                ]
                .spacing(2);
                if code == "no-search" {
                    body = body.push(rich::muted(tr.parts("desktop.home.scanWholeSave", &[]), vec![("link", Message::Scan(ScanScope::Full))], c, theme::SM, dir));
                }
                col = col.push(notice::alert(body.into(), dir));
            }
            Some(ScanOutcome::Ok { snapshot, .. }) if !ctx.scan.running => {
                col = col.push(notice::success(done_text(ctx, snapshot), dir));
            }
            _ => {}
        }

        if ctx.loading {
            col = col.push(widgets::para_muted(tr.t("desktop.home.loading"), dir).size(theme::SM));
        }
        let from_scan = ctx.data.snapshot_id.is_some() && ctx.data.snapshot_id == ctx.active_id;
        if from_scan && ctx.data.club_only && !ctx.loading {
            let club = ctx.data.players.source.my_club.clone().unwrap_or_default();
            col = col.push(widgets::para_muted(tr.f("desktop.home.clubLoaded", &[("club", s(club))]), dir));
        }
        if let (true, Some(active)) = (from_scan && !ctx.data.club_only && !ctx.loading, ctx.active_snapshot()) {
            let (lp, ls) = (ctx.data.players.len() as u64, ctx.data.staff.len() as u64);
            if lp < active.players || ls < active.staff {
                let mut from = Vec::new();
                if lp < active.players {
                    from.push(match ctx.data.players.source.search {
                        Some(n) => tr.f("desktop.home.loadedFrom.playersSearch", &[("count", num(n as f64))]),
                        None => tr.t("desktop.home.loadedFrom.playersBest"),
                    });
                }
                if ls < active.staff {
                    from.push(match ctx.data.staff.source.search {
                        Some(n) => tr.f("desktop.home.loadedFrom.staffSearch", &[("count", num(n as f64))]),
                        None => tr.t("desktop.home.loadedFrom.staffBest"),
                    });
                }
                let text = tr.f(
                    "desktop.home.partial",
                    &[
                        ("players", num(lp as f64)),
                        ("totalPlayers", num(active.players as f64)),
                        ("staff", num(ls as f64)),
                        ("totalStaff", num(active.staff as f64)),
                        ("loadedFrom", s(tr.list(&from))),
                    ],
                );
                col = col.push(widgets::para_muted(text, dir));
            }
        }

        if let Some(active) = ctx.active_snapshot().filter(|a| !a.version_ok) {
            let version = active.game_version.clone().unwrap_or_else(|| tr.t("desktop.home.version.unknown"));
            col = col.push(notice::notice(
                tr.t("desktop.home.version.title"),
                tr.f("desktop.home.version.body", &[("version", s(version)), ("game", s(active.game.clone()))]),
                dir,
            ));
        }
        if let Some(e) = &ctx.load_error {
            col = col.push(notice::notice(tr.t("desktop.home.loadError"), e.clone(), dir));
        }

        col = col.push(self.stored(ctx));
        col = col.push(about(ctx));
        page(col, 1024.0)
    }

    fn stored<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let c = ctx.colors();
        let disk: u64 = ctx.snapshots.iter().filter_map(|s| s.bytes).sum();
        let mut kept = tr.parts("desktop.home.stored.kept", &[("retention", s(tr.int(ctx.settings.retention)))]);
        if disk > 0 {
            kept.push(scoutreporter_i18n::Part::Text(format!(" {}", tr.f("desktop.home.stored.disk", &[("size", s(tr.bytes(disk)))]))));
        }
        let title_block = column![
            widgets::section_title(tr.t("desktop.home.stored.title")).width(Length::Fill).align_x(dir.text_start()),
            rich::muted(kept, vec![("link", Message::Go(Route::Growth))], c, theme::SMALL, dir),
        ]
        .spacing(2)
        .width(Length::Fill);
        let actions = button::group(
            vec![
                button::with_icon(Icon::FolderOpen, tr.t("desktop.home.stored.openFolder"), Kind::Ghost, Size::Md, dir).on_press(Message::OpenFolder).into(),
                button::outline(tr.t("desktop.home.stored.loadSample"), Size::Md).on_press(Message::LoadSample).into(),
            ],
            dir,
        );
        let head = container(dir.row([title_block.into(), actions]).spacing(12).align_y(Alignment::Center)).padding([12, 16]);

        let mut list = column![head, widgets::hr()];
        if ctx.snapshots.is_empty() {
            list = list.push(container(widgets::small(tr.t("desktop.home.stored.empty")).size(theme::SM)).padding([32, 16]).center_x(Length::Fill));
        } else {
            // Starred scans first, then the rest; newest first within each.
            let ordered = ctx.snapshots.iter().filter(|s| s.favorite).chain(ctx.snapshots.iter().filter(|s| !s.favorite));
            for (i, snap) in ordered.enumerate() {
                if i > 0 {
                    list = list.push(widgets::hr());
                }
                list = list.push(self.row(ctx, snap));
            }
        }
        panel(list).into()
    }

    fn row<'a>(&'a self, ctx: &'a Ctx, scan: &'a SnapshotInfo) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let label = ctx.scan_label(scan);
        let date_label = ctx.scan_date_label(scan);
        let in_use = ctx.active_id.as_deref() == Some(scan.id.as_str());
        let club_only = ctx.data.snapshot_id.as_deref() == Some(scan.id.as_str()) && ctx.data.club_only;
        let broader = scan.scope != Some(InfoScope::Club);

        let star = button::icon_styled(
            if scan.favorite { Icon::StarFilled } else { Icon::Star },
            16.0,
            32.0,
            if scan.favorite { icons::gold } else { icons::faint },
            theme::star_button(scan.favorite),
        )
        .on_press(Message::Star(scan.id.clone(), !scan.favorite));
        let star = widgets::title_tip(star, tr.t(if scan.favorite { "desktop.scanRow.starredTitle" } else { "desktop.scanRow.starTitle" }), Position::Bottom);

        let name_line: Element<'a, Message> = match &self.rename {
            Some((id, draft)) if id == &scan.id => {
                let mut input = text_input(&date_label, draft)
                    .on_input(Message::RenameInput)
                    .on_submit(Message::RenameSave)
                    .size(theme::SM)
                    .font(fonts::SEMIBOLD)
                    .padding([5, 8])
                    .width(Length::Fixed(320.0))
                    .style(theme::field);
                if let Some(idv) = &self.rename_input {
                    input = input.id(idv.clone());
                }
                if dir.rtl {
                    input = input.align_x(iced::alignment::Horizontal::Right);
                }
                dir.row([
                    input.into(),
                    button::icon(Icon::Check, Kind::Icon, Size::Sm).on_press(Message::RenameSave).into(),
                    button::icon(Icon::X, Kind::Icon, Size::Sm).on_press(Message::RenameCancel).into(),
                ])
                .spacing(4)
                .align_y(Alignment::Center)
                .into()
            }
            _ => {
                let pencil = button::icon_styled(Icon::Pencil, 14.0, 24.0, icons::muted, theme::button_icon).on_press(Message::StartRename(scan.id.clone()));
                let mut items: Vec<Element<'a, Message>> = vec![widgets::strong(label.clone()).into(), widgets::title_tip(pencil, tr.t("desktop.scanRow.renameTitle"), Position::Bottom)];
                if in_use {
                    let badge = tr.t(if club_only { "desktop.scanRow.inUseClub" } else { "desktop.scanRow.inUse" });
                    items.push(container(text(badge).size(theme::TINY).font(fonts::SEMIBOLD)).padding([2, 6]).style(theme::badge_accent).into());
                }
                if !scan.version_ok {
                    items.push(text(tr.t("desktop.scanRow.versionDiffers")).size(theme::TINY).style(theme::red_text).into());
                }
                dir.row(items).spacing(8).align_y(Alignment::Center).into()
            }
        };

        let mut details = String::new();
        if scan.name.as_deref().is_some_and(|n| !n.is_empty()) {
            details.push_str(&date_label);
            details.push_str(" · ");
        }
        details.push_str(&details_line(ctx, scan));
        let info = column![name_line, widgets::para_muted(details, dir)].spacing(2).width(Length::Fill);

        let mut actions: Vec<Element<'a, Message>> = Vec::new();
        let use_disabled = ctx.loading || (in_use && (!club_only || !broader));
        actions.push(button::outline(tr.t("desktop.scanRow.use"), Size::Sm).on_press_maybe((!use_disabled).then(|| Message::Use(scan.id.clone()))).into());
        if scan.my_club.is_some() && broader {
            let disabled = ctx.loading || (in_use && club_only);
            actions.push(button::outline(tr.t("desktop.scanRow.useClub"), Size::Sm).on_press_maybe((!disabled).then(|| Message::UseClub(scan.id.clone()))).into());
        }
        actions.push(button::icon(Icon::Trash, Kind::Red, Size::Sm).on_press(Message::Delete(scan.id.clone())).into());

        container(dir.row([star, info.into(), button::group(actions, dir)]).spacing(12).align_y(Alignment::Center))
            .padding([10, 16])
            .width(Length::Fill)
            .into()
    }
}

/// "47 players · 12 staff · Club · FM27 27.0 · scanned ... · 3 MB · ..." for a stored scan.
pub fn details_line(ctx: &Ctx, scan: &SnapshotInfo) -> String {
    let tr = &ctx.tr;
    let search = search_text(tr, scan.search_players.unwrap_or(0) as u64, scan.search_staff.unwrap_or(0) as u64);
    let full = matches!(scan.scope, None | Some(InfoScope::Full));
    let in_use = ctx.active_id.as_deref() == Some(scan.id.as_str());
    let mut parts = vec![
        tr.f("desktop.counts.players", &[("count", num(scan.players as f64))]),
        tr.f("desktop.counts.staff", &[("count", num(scan.staff as f64))]),
        scan.my_club.clone().unwrap_or_else(|| tr.t("desktop.home.details.noClub")),
        format!("{} {}", scan.game, scan.game_version.clone().unwrap_or_default()).trim().to_string(),
        tr.f("desktop.home.details.scanned", &[("time", s(tr.date_time_medium(&scan.scanned_at)))]),
    ];
    if let Some(b) = scan.bytes {
        parts.push(tr.bytes(b));
    }
    if scan.scope == Some(InfoScope::Search) {
        parts.push(tr.f("desktop.home.details.search", &[("search", s(search.clone()))]));
    }
    if scan.scope == Some(InfoScope::Club) && !in_use {
        parts.push(tr.t("desktop.scanRow.inUseClub"));
    }
    if full && !scan.sample {
        parts.push(tr.t("desktop.home.details.wholeSave"));
    }
    if full && (scan.search_players.unwrap_or(0) > 0 || scan.search_staff.unwrap_or(0) > 0) {
        parts.push(tr.f("desktop.home.details.fmSearch", &[("search", s(search))]));
    }
    parts.retain(|p| !p.is_empty());
    parts.join(" · ")
}

/// FM's search result sizes as text: "12 players and 3 staff", "3 staff" or "12 players".
fn search_text(tr: &Tr, players: u64, staff: u64) -> String {
    if players > 0 && staff > 0 {
        tr.f("desktop.counts.playersAndStaff", &[("players", num(players as f64)), ("staff", num(staff as f64))])
    } else if staff > 0 {
        tr.f("desktop.counts.staff", &[("count", num(staff as f64))])
    } else {
        tr.f("desktop.counts.players", &[("count", num(players as f64))])
    }
}

fn done_text<'a>(ctx: &Ctx, snap: &SnapshotInfo) -> Element<'a, Message> {
    let tr = &ctx.tr;
    let has_club = if snap.my_club.is_some() { "yes" } else { "no" };
    let mut args = vec![
        ("players", num(snap.players as f64)),
        ("staff", num(snap.staff as f64)),
        ("hasClub", s(has_club)),
        ("club", s(snap.my_club.clone().unwrap_or_default())),
    ];
    let key = if snap.scope == Some(InfoScope::Search) {
        args.push(("search", s(search_text(tr, snap.search_players.unwrap_or(0) as u64, snap.search_staff.unwrap_or(0) as u64))));
        "desktop.home.doneSearch"
    } else {
        "desktop.home.doneFull"
    };
    rich::view(
        tr.parts(key, &args),
        vec![("playersLink", Message::Go(Route::Players)), ("squadLink", Message::Go(Route::Squad)), ("growthLink", Message::Go(Route::Growth))],
        ctx.colors(),
        theme::SM,
        ctx.dir,
    )
}

fn about<'a>(ctx: &Ctx) -> Element<'a, Message> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let c = ctx.colors();
    panel(
        column![
            widgets::section_title(tr.t("desktop.home.about.title")).width(Length::Fill).align_x(dir.text_start()),
            widgets::para_muted(
                tr.f(
                    "desktop.home.about.version",
                    &[
                        ("version", s(ctx.version)),
                        // The game versions the reader's offsets are verified on ("27.0, 27.1, 27.2").
                        ("fm27", s(scoutreporter_reader::fields::FM27.supported_version())),
                        ("fm26", s(scoutreporter_reader::fields::FM26.supported_version())),
                    ],
                ),
                dir,
            ),
            rich::muted(tr.parts("desktop.home.about.reader", &[]), vec![("link", Message::OpenUrl("https://github.com/mavarobli/FMSuperScout"))], c, theme::SMALL, dir),
            rich::muted(
                tr.parts("desktop.home.about.credits", &[]),
                vec![
                    ("matchLab", Message::OpenUrl("https://github.com/caiograco289/Fm-Match-Lab")),
                    ("scoring", Message::OpenUrl("https://github.com/jamiebolden/fm-scoring")),
                ],
                c,
                theme::SMALL,
                dir,
            ),
        ]
        .spacing(6),
    )
    .padding([12, 16])
    .into()
}

type ButtonStyle = fn(&Theme, iced::widget::button::Status) -> iced::widget::button::Style;
type SvgStyle = fn(&Theme, iced::widget::svg::Status) -> iced::widget::svg::Style;
type ContainerStyle = fn(&Theme) -> container::Style;

/// Where the scan button group sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// In the dark app bar.
    Bar,
    /// On the Scans page, as the main action.
    Page,
}

/// Scan search, Scan club and Scan save: one group with the radar icon in its own section and
/// the buttons side by side. While a scan runs, the buttons give way to its progress (ScanButton.tsx).
pub fn scan_button<'a, M: Clone + 'a>(ctx: &Ctx, variant: Variant, on_scan: impl Fn(ScanScope) -> M) -> Element<'a, M> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let bar = variant == Variant::Bar;
    let (h, ts) = if bar { (32.0, theme::SMALL) } else { (40.0, theme::SM) };
    let style: ButtonStyle = if bar { theme::bar_button } else { theme::page_scan_button };
    let icon_style: SvgStyle = if bar { icons::on_chrome } else { icons::accent };
    let frame: ContainerStyle = if bar { bar_group } else { page_group };
    let cell: ContainerStyle = if bar { bar_icon_cell } else { page_icon_cell };
    let radar = container(icons::icon(Icon::Radar, 16.0).style(icon_style)).padding([0, if bar { 8 } else { 12 }]).center_y(Length::Fixed(h)).style(cell);
    let mut items: Vec<Element<'a, M>> = vec![radar.into()];
    if ctx.scan.running {
        let share = ctx.scan.progress.as_ref().map_or(0.0, |p| (p.progress * 100.0).round() / 100.0);
        let label = tr.f("desktop.scanButton.scanning", &[("progress", num(share))]);
        items.push(divider(bar));
        items.push(container(text(label).size(ts).font(fonts::SEMIBOLD)).padding([0, 12]).center_y(Length::Fixed(h)).into());
    } else {
        for (scope, key, tip) in [
            (ScanScope::Search, "desktop.scanButton.search", "desktop.scanButton.searchTitle"),
            (ScanScope::Club, "desktop.scanButton.club", "desktop.scanButton.clubTitle"),
            (ScanScope::Full, "desktop.scanButton.save", "desktop.scanButton.saveTitle"),
        ] {
            let b = iced::widget::button(container(text(tr.t(key)).size(ts).font(fonts::SEMIBOLD)).center_y(Length::Fill))
                .height(h)
                .padding([0, if bar { 10 } else { 16 }])
                .style(style)
                .on_press(on_scan(scope));
            items.push(divider(bar));
            items.push(widgets::title_tip(b, tr.t(tip), Position::Bottom));
        }
    }
    container(dir.row(items).align_y(Alignment::Center)).height(h).style(frame).clip(true).into()
}

/// A line between the group's parts (`divide-x`).
fn divider<'a, M: 'a>(bar: bool) -> Element<'a, M> {
    container(iced::widget::space()).width(1).height(Length::Fill).style(move |t: &Theme| {
        let c = theme::colors(t);
        container::Style { background: Some(if bar { theme::alpha(c.on_chrome, 0.3) } else { c.line }.into()), ..Default::default() }
    })
    .into()
}

fn bar_group(t: &Theme) -> container::Style {
    let c = theme::colors(t);
    container::Style {
        border: iced::Border { color: theme::alpha(c.on_chrome, 0.3), width: 1.0, radius: theme::RADIUS.into() },
        text_color: Some(c.on_chrome),
        ..Default::default()
    }
}

fn page_group(t: &Theme) -> container::Style {
    let c = theme::colors(t);
    container::Style {
        background: Some(c.surface.into()),
        border: iced::Border { color: c.line, width: 1.0, radius: theme::RADIUS.into() },
        text_color: Some(c.ink),
        ..Default::default()
    }
}

fn bar_icon_cell(t: &Theme) -> container::Style {
    container::Style { background: Some(theme::alpha(theme::colors(t).on_chrome, 0.1).into()), ..Default::default() }
}

fn page_icon_cell(t: &Theme) -> container::Style {
    container::Style { background: Some(theme::colors(t).paper.into()), ..Default::default() }
}
