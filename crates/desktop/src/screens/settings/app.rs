//! Settings > App: the desktop app's own settings (port of packages/ui/desktop/DesktopSettings.tsx),
//! plus the data folder. Saved to settings.json through `Request::PatchSettings`.

use iced::widget::{checkbox, column, container, pick_list, text_input};
use iced::{Alignment, Element, Length};
use scoutreporter_core::desktop::bridge::UpdateState;
use scoutreporter_core::scan::schema::ScanDatabase;
use serde_json::json;

use crate::ctx::Ctx;
use crate::fonts;
use crate::i18n::s;
use crate::icons::Icon;
use crate::rtl::Dir;
use crate::screens::{Action, Request};
use crate::theme;
use crate::widgets::button::{self, Kind, Size};
use crate::widgets::{self, panel};

#[derive(Debug, Default)]
pub struct State {
    /// The number typed into "Keep ... scans" (saved on Enter or when it is a valid number).
    retention: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Message {
    /// "Use CA, PA and hidden attributes" (on means hideHidden false).
    Hidden(bool),
    Hotkey(bool),
    KeepRunning(bool),
    Database(DatabaseChoice),
    Retention(String),
    RetentionSave,
    CheckUpdates(bool),
    CheckNow,
    UsageStats(bool),
    OpenFolder,
}

/// A database option for the select.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DatabaseChoice {
    pub value: ScanDatabase,
    label: String,
}

impl std::fmt::Display for DatabaseChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

fn patch(v: serde_json::Value) -> Action<Message> {
    Action::request(Request::PatchSettings(v))
}

impl State {
    pub fn update(&mut self, msg: Message, ctx: &mut Ctx) -> Action<Message> {
        match msg {
            // Changes what the screens get: save, then load the scan in use again.
            Message::Hidden(on) => patch(json!({ "hideHidden": !on })).and(Request::ReloadActive),
            Message::Hotkey(on) => patch(json!({ "hotkey": on })),
            Message::KeepRunning(on) => patch(json!({ "keepRunning": on })),
            Message::Database(d) => patch(json!({ "database": d.value.as_str() })),
            Message::Retention(v) => {
                self.retention = Some(v);
                Action::none()
            }
            Message::RetentionSave => {
                let Some(draft) = self.retention.take() else { return Action::none() };
                match draft.trim().parse::<f64>() {
                    Ok(n) if n.is_finite() && n != ctx.settings.retention as f64 => patch(json!({ "retention": n })),
                    _ => Action::none(),
                }
            }
            Message::CheckUpdates(on) => patch(json!({ "checkUpdates": on })),
            Message::CheckNow => Action::request(Request::CheckForUpdate),
            Message::UsageStats(on) => patch(json!({ "usageStats": on })),
            Message::OpenFolder => Action::request(Request::OpenDataFolder),
        }
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let st = &ctx.settings;
        let t = |k: &str| tr.t(&format!("desktop.settings.{k}"));

        let dbs = [ScanDatabase::Men, ScanDatabase::Women, ScanDatabase::Both];
        let options: Vec<DatabaseChoice> = dbs.iter().map(|d| DatabaseChoice { value: *d, label: t(&format!("databases.{}", d.as_str())) }).collect();
        let selected = options.iter().find(|o| o.value == st.database).cloned();
        let database = dir
            .row([
                widgets::strong(t("database")).into(),
                pick_list(options, selected, Message::Database).text_size(theme::SM).padding([5, 8]).style(theme::select).menu_style(theme::menu).into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center);
        let retention_value = self.retention.clone().unwrap_or_else(|| st.retention.to_string());
        let keep = dir
            .row([
                widgets::strong(t("keep")).into(),
                text_input("", &retention_value)
                    .on_input(Message::Retention)
                    .on_submit(Message::RetentionSave)
                    .size(theme::SM)
                    .padding([5, 8])
                    .width(72)
                    .align_x(iced::alignment::Horizontal::Right)
                    .style(theme::field)
                    .into(),
                widgets::small(t("keepSuffix")).into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center);
        let mut retention_row: Vec<Element<'a, Message>> = vec![database.into(), keep.into()];
        if self.retention.is_some() {
            retention_row.push(button::outline(tr.t("common.save"), Size::Sm).on_press(Message::RetentionSave).into());
        }

        let scanning = column![
            widgets::section_title(t("scanning")),
            toggle(t("hidden.title"), t("hidden.body"), !st.hide_hidden, (!ctx.loading).then_some(Message::Hidden as fn(bool) -> Message), dir),
            toggle(t("hotkey.title"), t("hotkey.body"), st.hotkey, Some(Message::Hotkey), dir),
            toggle(t("keepRunning.title"), t("keepRunning.body"), st.keep_running, Some(Message::KeepRunning), dir),
            dir.row(retention_row).spacing(20).align_y(Alignment::Center),
            widgets::para_muted(t("retentionNote"), dir),
        ]
        .spacing(12);

        let updates = column![
            widgets::section_title(t("updates")),
            toggle_with(t("checkUpdates.title"), t("checkUpdates.body"), Some(status_line(ctx, &ctx.update)), st.check_updates, Some(Message::CheckUpdates), dir),
            container(
                button::outline(if ctx.update.checking { t("checking") } else { t("checkNow") }, Size::Sm).on_press_maybe((!ctx.update.checking).then_some(Message::CheckNow))
            )
            .width(Length::Fill)
            .align_x(dir.start()),
        ]
        .spacing(12);

        let privacy = column![widgets::section_title(t("privacy")), toggle(t("usageStats.title"), t("usageStats.body"), st.usage_stats, Some(Message::UsageStats), dir)].spacing(12);

        let folder = container(
            button::with_icon(Icon::FolderOpen, tr.t("desktop.home.stored.openFolder"), Kind::Outline, Size::Sm, dir).on_press(Message::OpenFolder),
        )
        .width(Length::Fill)
        .align_x(dir.start());
        let path = widgets::para_muted(ctx.paths.user_data.display().to_string(), dir).size(theme::TINY);

        panel(column![scanning, widgets::hr(), updates, widgets::hr(), privacy, widgets::hr(), column![folder, path].spacing(4)].spacing(16))
            .padding([16, 20])
            .into()
    }
}

/// Under "Check for updates": what the last check found.
fn status_line(ctx: &Ctx, u: &UpdateState) -> (String, bool) {
    let tr = &ctx.tr;
    if u.checking {
        (tr.t("desktop.settings.checking"), false)
    } else if let Some(e) = &u.error {
        (e.clone(), true)
    } else if let (true, Some(latest)) = (u.available, &u.latest) {
        (tr.f("desktop.settings.updateAvailable", &[("latest", s(latest.version.clone())), ("current", s(u.current.clone()))]), false)
    } else if u.checked_at.is_some() {
        (tr.f("desktop.settings.upToDate", &[("current", s(u.current.clone()))]), false)
    } else {
        (tr.f("desktop.settings.version", &[("current", s(u.current.clone()))]), false)
    }
}

fn toggle<'a>(title: String, body: String, checked: bool, on: Option<fn(bool) -> Message>, dir: Dir) -> Element<'a, Message> {
    toggle_with(title, body, None, checked, on, dir)
}

/// A checkbox with a bold title and a muted explanation (Toggle in DesktopSettings.tsx).
fn toggle_with<'a>(title: String, body: String, extra: Option<(String, bool)>, checked: bool, on: Option<fn(bool) -> Message>, dir: Dir) -> Element<'a, Message> {
    let mut b = checkbox(checked).size(16).style(theme::check);
    if let Some(f) = on {
        b = b.on_toggle(f);
    }
    let mut text = column![widgets::para(title, dir).font(fonts::SEMIBOLD), widgets::para_muted(body, dir)].spacing(2).width(Length::Fill);
    if let Some((line, error)) = extra {
        let mut t = widgets::para_muted(line, dir);
        if error {
            t = t.style(theme::red_text);
        }
        text = text.push(t);
    }
    dir.row([container(b).padding(iced::Padding { top: 2.0, ..Default::default() }).into(), text.into()]).spacing(8).align_y(Alignment::Start).into()
}
