//! Named shortlists for the scan's career (Shortlists.tsx): pick or make a list, set each player's
//! status and note, compare them. Lists of other careers are listed (read only) so nothing seems
//! lost. Stored under "scoutReporterScouting" with the web app's JSON.

use std::collections::HashMap;

use iced::widget::{button, column, container, pick_list, text, text_input};
use iced::{Alignment, Element, Length, Theme};
use scoutreporter_core::scouting::dataset::DatasetInfo;
use scoutreporter_core::scouting::fee::fee_status_of;
use scoutreporter_core::scouting::shortlists::{ENTRY_STATUSES, EntryStatus, ScoutingStore, Shortlist, resolve_entries};

use super::fee_cell;
use super::glyphs::{Glyph, glyph};
use crate::ctx::Ctx;
use crate::fonts;
use crate::i18n::{num, s};
use crate::icons::{self, Icon};
use crate::rtl::Dir;
use crate::theme;
use crate::widgets::button::{self as btn, Kind, Size};
use crate::widgets::{self, panel};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Idle,
    Rename,
    New,
}

#[derive(Debug, Default)]
pub struct Ui {
    pub mode: Mode,
    pub name: String,
    /// Notes being typed, by player ID (saved on Enter or when another list action happens).
    pub notes: HashMap<String, String>,
    pub confirm_delete: bool,
    pub others_open: bool,
}

/// A list in the select.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListChoice {
    pub id: String,
    label: String,
}

impl std::fmt::Display for ListChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusChoice {
    pub status: EntryStatus,
    label: String,
}

impl std::fmt::Display for StatusChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Choose(ListChoice),
    StartRename,
    StartNew,
    Name(String),
    Submit,
    Cancel,
    Delete,
    ConfirmDelete,
    CancelDelete,
    Compare,
    Status(String, StatusChoice),
    Note(String, String),
    CommitNote(String),
    Remove(String),
    Open(String),
    TrySquad(String),
    ToggleOthers,
}

/// What the list does after a shortlist message.
pub enum Outcome {
    None,
    /// The store changed: save it.
    Changed,
    /// Compare these players.
    Compare(Vec<String>),
    Open(String),
    TrySquad(String),
}

fn status_key(st: EntryStatus) -> &'static str {
    match st {
        EntryStatus::Watching => "watching",
        EntryStatus::Compare => "compare",
        EntryStatus::Passed => "passed",
    }
}

/// A scope's name: a career, or the sample.
fn scope_name(ctx: &Ctx, scope: &str, label: &str) -> String {
    if scope.starts_with("sample:") || scope == "scan-sample" {
        let name = if label.is_empty() { scope.trim_start_matches("sample:") } else { label };
        ctx.tr.f("scouting.shortlist.sampleScope", &[("name", s(name))])
    } else {
        label.to_string()
    }
}

impl Ui {
    /// Save typed notes; true when one changed the store.
    pub fn commit_notes(&mut self, store: &mut ScoutingStore, scope: &str) -> bool {
        let Some(list_id) = store.active_shortlist(scope).map(|l| l.id.clone()) else {
            self.notes.clear();
            return false;
        };
        let mut changed = false;
        for (id, note) in self.notes.drain() {
            let note: String = note.chars().take(280).collect();
            let same = store.shortlists.iter().find(|l| l.id == list_id).and_then(|l| l.entries.iter().find(|e| e.id == id)).is_some_and(|e| e.note == note);
            if !same {
                store.update_entry(&list_id, &id, None, Some(&note));
                changed = true;
            }
        }
        changed
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(&mut self, msg: Message, store: &mut ScoutingStore, d: &DatasetInfo, default_name: &str, ref_id: Option<&str>, now: &str, present: impl Fn(&str) -> bool) -> Outcome {
        let scope = d.scope.as_str();
        let notes_changed = !matches!(msg, Message::Note(..)) && self.commit_notes(store, scope);
        let active_id = store.active_shortlist(scope).map(|l| l.id.clone());
        let out = match msg {
            Message::Choose(c) => {
                if store.set_active_shortlist(scope, &c.id) {
                    Outcome::Changed
                } else {
                    Outcome::None
                }
            }
            Message::StartRename => {
                self.name = store.active_shortlist(scope).map(|l| l.name.clone()).unwrap_or_default();
                self.mode = Mode::Rename;
                Outcome::None
            }
            Message::StartNew => {
                let taken = store.shortlists.iter().any(|l| l.scope == scope && l.name == default_name);
                self.name = if taken { String::new() } else { default_name.to_string() };
                self.mode = Mode::New;
                Outcome::None
            }
            Message::Name(v) => {
                self.name = v.chars().take(60).collect();
                Outcome::None
            }
            Message::Submit => {
                let mode = std::mem::take(&mut self.mode);
                match (mode, &active_id) {
                    (Mode::Rename, Some(id)) => {
                        store.rename_shortlist(id, &self.name);
                        Outcome::Changed
                    }
                    (Mode::New, _) => {
                        let name = if self.name.trim().is_empty() { default_name.to_string() } else { self.name.clone() };
                        store.create_shortlist(&name, scope, &d.scope_label, now);
                        Outcome::Changed
                    }
                    _ => Outcome::None,
                }
            }
            Message::Cancel => {
                self.mode = Mode::Idle;
                Outcome::None
            }
            Message::Delete => {
                let empty = store.active_shortlist(scope).is_none_or(|l| l.entries.is_empty());
                match (&active_id, empty) {
                    (Some(id), true) => {
                        store.delete_shortlist(id);
                        Outcome::Changed
                    }
                    (Some(_), false) => {
                        self.confirm_delete = true;
                        Outcome::None
                    }
                    _ => Outcome::None,
                }
            }
            Message::ConfirmDelete => {
                self.confirm_delete = false;
                match &active_id {
                    Some(id) => {
                        store.delete_shortlist(id);
                        Outcome::Changed
                    }
                    None => Outcome::None,
                }
            }
            Message::CancelDelete => {
                self.confirm_delete = false;
                Outcome::None
            }
            Message::Compare => {
                let ids: Vec<String> = store
                    .active_shortlist(scope)
                    .map(|l| l.entries.iter().filter(|e| e.status != EntryStatus::Passed && present(&e.id)).map(|e| e.id.clone()).collect())
                    .unwrap_or_default();
                match ref_id {
                    Some(r) if !ids.iter().any(|i| i == r) => Outcome::Compare(std::iter::once(r.to_string()).chain(ids).collect()),
                    _ => Outcome::Compare(ids),
                }
            }
            Message::Status(id, c) => match &active_id {
                Some(list) => {
                    store.update_entry(list, &id, Some(c.status), None);
                    Outcome::Changed
                }
                None => Outcome::None,
            },
            Message::Note(id, v) => {
                self.notes.insert(id, v.chars().take(280).collect());
                Outcome::None
            }
            Message::CommitNote(_) => Outcome::None,
            Message::Remove(id) => match &active_id {
                Some(list) => {
                    store.remove_from_shortlist(list, &id);
                    Outcome::Changed
                }
                None => Outcome::None,
            },
            Message::Open(id) => Outcome::Open(id),
            Message::TrySquad(id) => Outcome::TrySquad(id),
            Message::ToggleOthers => {
                self.others_open = !self.others_open;
                Outcome::None
            }
        };
        match out {
            Outcome::None if notes_changed => Outcome::Changed,
            o => o,
        }
    }
}

/// The bookmark in a list row (ShortlistToggle).
pub fn toggle<'a, M: Clone + 'a>(ctx: &Ctx, name: &str, on: bool, list_name: Option<&str>, msg: M) -> Element<'a, M> {
    let tr = &ctx.tr;
    let label = if on {
        tr.f("scouting.shortlist.removeFrom", &[("name", s(name)), ("list", s(list_name.unwrap_or_default()))])
    } else if let Some(l) = list_name {
        tr.f("scouting.shortlist.addTo", &[("name", s(name)), ("list", s(l))])
    } else {
        tr.f("scouting.shortlist.addNew", &[("name", s(name))])
    };
    let icon = if on { glyph(Glyph::BookmarkCheck, 16.0).style(|t: &Theme, _| iced::widget::svg::Style { color: Some(theme::colors(t).series1) }) } else { glyph(Glyph::Bookmark, 16.0).style(icons::faint) };
    let b = button(icon).padding(4).style(theme::button_icon).on_press(msg);
    iced::widget::tooltip(b, container(widgets::small(label)).padding([4, 8]).style(theme::floating), iced::widget::tooltip::Position::Left).into()
}

fn header_cell<'a>(label: String, width: Length, end: bool, dir: Dir) -> Element<'a, Message> {
    container(text(label).size(theme::TINY).font(fonts::SEMIBOLD).style(theme::muted)).width(width).padding([6, 8]).align_x(if end { dir.end() } else { dir.start() }).into()
}

#[allow(clippy::too_many_arguments)]
pub fn view<'a>(
    ctx: &'a Ctx,
    ui: &'a Ui,
    store: &'a ScoutingStore,
    d: &DatasetInfo,
    has_ref: bool,
    lookup: impl Fn(&str) -> Option<&'a scoutreporter_core::Player>,
    in_squad: impl Fn(&str) -> bool,
    has_squad: bool,
) -> Element<'a, Message> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let t = |k: &str| tr.t(&format!("scouting.shortlist.{k}"));
    let scope = d.scope.as_str();
    let in_scope: Vec<&Shortlist> = store.shortlists.iter().filter(|l| l.scope == scope).collect();
    let others: Vec<&Shortlist> = store.shortlists.iter().filter(|l| l.scope != scope).collect();
    let active = store.active_shortlist(scope);
    let entries = active.map(|l| resolve_entries(l, scope, &lookup)).unwrap_or_default();
    let to_compare = entries.iter().filter(|e| e.player.is_some() && e.entry.status != EntryStatus::Passed).count();

    let mut actions: Vec<Element<'a, Message>> = Vec::new();
    if !in_scope.is_empty() && ui.mode == Mode::Idle {
        let choices: Vec<ListChoice> = in_scope
            .iter()
            .map(|l| ListChoice { id: l.id.clone(), label: tr.f("scouting.shortlist.listOption", &[("name", s(l.name.clone())), ("count", num(l.entries.len() as f64))]) })
            .collect();
        let selected = active.and_then(|a| choices.iter().find(|c| c.id == a.id).cloned());
        actions.push(pick_list(choices, selected, Message::Choose).text_size(theme::SM).padding([7, 8]).style(theme::select).menu_style(theme::menu).into());
    }
    if ui.mode != Mode::Idle {
        let input = text_input(&t("listName"), &ui.name).on_input(Message::Name).on_submit(Message::Submit).size(theme::SM).padding([7, 8]).width(200).style(theme::field);
        actions.push(input.into());
        actions.push(btn::outline(if ui.mode == Mode::New { t("create") } else { t("rename") }, Size::Md).on_press(Message::Submit).into());
        actions.push(btn::ghost(t("cancel"), Size::Md).on_press(Message::Cancel).into());
    } else {
        if active.is_some() {
            actions.push(btn::icon(Icon::Pencil, Kind::Ghost, Size::Md).on_press(Message::StartRename).into());
            actions.push(btn::icon(Icon::Trash, Kind::Ghost, Size::Md).on_press(Message::Delete).into());
        }
        let plus: Element<'a, Message> = glyph(Glyph::Plus, 16.0).into();
        let new_label = dir.row([plus, text(t("new")).size(theme::SM).font(fonts::SEMIBOLD).into()]).spacing(6).align_y(Alignment::Center);
        actions.push(button(container(new_label).center_y(Length::Fill)).height(36).padding([0, 14]).style(theme::button_outline).on_press(Message::StartNew).into());
        let can = to_compare >= 1 && (to_compare >= 2 || has_ref);
        let count = num(to_compare as f64);
        let label = if has_ref { tr.f("scouting.shortlist.compareWithStarter", &[("count", count)]) } else { tr.f("scouting.shortlist.compare", &[("count", count)]) };
        let cmp: Element<'a, Message> = glyph(Glyph::Compare, 16.0).style(icons::on_accent).into();
        let cmp_label = dir.row([cmp, text(label).size(theme::SM).font(fonts::SEMIBOLD).into()]).spacing(6).align_y(Alignment::Center);
        actions.push(button(container(cmp_label).center_y(Length::Fill)).height(36).padding([0, 14]).style(theme::button_primary).on_press_maybe(can.then_some(Message::Compare)).into());
    }
    let head = dir
        .row([
            column![
                widgets::section_title(t("title")).width(Length::Fill).align_x(dir.text_start()),
                widgets::para_muted(tr.f("scouting.shortlist.scopeNote", &[("scope", s(scope_name(ctx, scope, &d.scope_label)))]), dir),
            ]
            .spacing(2)
            .width(Length::Fill)
            .into(),
            super::fm27::wrap_row(actions, dir),
        ])
        .spacing(12)
        .align_y(Alignment::Center);
    let mut body: Vec<Element<'a, Message>> = vec![container(head).padding([12, 16]).into(), widgets::hr().into()];

    match active {
        None => body.push(container(widgets::para_muted(t("empty"), dir).size(theme::SM)).padding([16, 16]).into()),
        Some(_) if entries.is_empty() => body.push(container(widgets::para_muted(t("emptyList"), dir).size(theme::SM)).padding([16, 16]).into()),
        Some(list) => {
            let widths = [Length::FillPortion(3), Length::Fixed(110.0), Length::Fixed(50.0), Length::Fixed(140.0), Length::Fixed(120.0), Length::Fixed(170.0), Length::FillPortion(3), Length::Fixed(44.0)];
            let heads = [
                (t("columns.player"), false),
                (t("columns.position"), false),
                (t("columns.age"), true),
                (t("columns.fee"), true),
                (t("columns.wage"), true),
                (t("columns.status"), false),
                (t("columns.note"), false),
                (String::new(), false),
            ];
            let header = dir.row(heads.into_iter().zip(widths).map(|((l, end), w)| header_cell(l, w, end, dir)));
            body.push(container(header).style(theme::table_header).into());
            body.push(widgets::hr().into());
            let statuses: Vec<StatusChoice> = ENTRY_STATUSES.iter().map(|&st| StatusChoice { status: st, label: t(&format!("status.{}", status_key(st))) }).collect();
            for e in &entries {
                let entry = e.entry;
                let snap = &entry.snapshot;
                let raw = e.player.map(|p| &p.raw);
                let mut who: Vec<Element<'a, Message>> = vec![match raw {
                    Some(r) => button(text(r.player.clone()).size(theme::SM).font(fonts::SEMIBOLD)).padding(0).style(super::link_ink).on_press(Message::Open(entry.id.clone())).into(),
                    None => text(snap.name.clone()).size(theme::SM).font(fonts::SEMIBOLD).into(),
                }];
                if raw.is_none() {
                    let date = if entry.last_seen_at.is_empty() { t("unknownDate") } else { tr.date(&entry.last_seen_at) };
                    who.push(widgets::small(tr.f("scouting.shortlist.missing", &[("date", s(date))])).size(theme::TINY).into());
                }
                if raw.is_some() && has_squad && !in_squad(&entry.id) {
                    who.push(btn::link(t("tryInSquad")).on_press(Message::TrySquad(entry.id.clone())).into());
                }
                let position = raw.map(|r| r.position.clone()).unwrap_or_else(|| snap.position.clone());
                let age = raw.map(|r| r.age as f64).unwrap_or(snap.age);
                let fee_text = raw.map(|r| r.transfer_value_range.clone()).unwrap_or_else(|| snap.fee.clone());
                let free = raw.map(|r| r.free_agent == Some(true)).unwrap_or(snap.free_agent == Some(true));
                let fee = fee_status_of(fee_text.as_deref(), free);
                let wage = raw.and_then(|r| r.wage.clone()).or_else(|| snap.wage.clone()).filter(|w| !w.is_empty()).unwrap_or_else(|| t("unknown"));
                let selected = statuses.iter().find(|c| c.status == entry.status).cloned();
                let id = entry.id.clone();
                let status = pick_list(statuses.clone(), selected, move |c| Message::Status(id.clone(), c)).text_size(theme::SMALL).padding([5, 6]).style(theme::select).menu_style(theme::menu);
                let note_value = ui.notes.get(&entry.id).cloned().unwrap_or_else(|| entry.note.clone());
                let (id_n, id_c) = (entry.id.clone(), entry.id.clone());
                let note = text_input(&t("notePlaceholder"), &note_value)
                    .on_input(move |v| Message::Note(id_n.clone(), v))
                    .on_submit(Message::CommitNote(id_c))
                    .size(theme::SMALL)
                    .padding([5, 8])
                    .style(theme::field);
                let remove = btn::icon(Icon::X, Kind::Ghost, Size::Sm).on_press(Message::Remove(entry.id.clone()));
                let cell = |el: Element<'a, Message>, w: Length, end: bool| -> Element<'a, Message> { container(el).width(w).padding([6, 8]).align_x(if end { dir.end() } else { dir.start() }).into() };
                let cells = vec![
                    cell(column(who).spacing(2).into(), widths[0], false),
                    cell(widgets::small(position).into(), widths[1], false),
                    cell(text(tr.int(age)).size(theme::SM).into(), widths[2], true),
                    cell(fee_cell(ctx, fee, fee_text.as_deref()), widths[3], true),
                    cell(widgets::small(wage).into(), widths[4], true),
                    cell(status.into(), widths[5], false),
                    cell(note.into(), widths[6], false),
                    cell(remove.into(), widths[7], true),
                ];
                let passed = entry.status == EntryStatus::Passed;
                let row = container(dir.row(cells).align_y(Alignment::Center)).style(move |t: &Theme| container::Style {
                    text_color: passed.then(|| theme::alpha(theme::colors(t).ink, 0.6)),
                    ..Default::default()
                });
                body.push(row.into());
                body.push(widgets::hr().into());
            }
            let _ = list;
        }
    }

    if !others.is_empty() {
        let summary = button(widgets::small(tr.f("scouting.shortlist.otherScopes", &[("count", num(others.len() as f64))])))
            .padding(0)
            .style(super::link_muted)
            .on_press(Message::ToggleOthers);
        let mut col: Vec<Element<'a, Message>> = vec![summary.into()];
        if ui.others_open {
            for l in &others {
                let line = tr.f("scouting.shortlist.otherScopeLine", &[("scope", s(scope_name(ctx, &l.scope, &l.scope_label))), ("count", num(l.entries.len() as f64))]);
                let mut item: Vec<Element<'a, Message>> = vec![dir.row([text(l.name.clone()).size(theme::SMALL).font(fonts::SEMIBOLD).into(), widgets::small(line).into()]).spacing(4).into()];
                if !l.entries.is_empty() {
                    item.push(widgets::para_muted(l.entries.iter().map(|e| e.snapshot.name.clone()).collect::<Vec<_>>().join(", "), dir).into());
                }
                col.push(column(item).spacing(2).into());
            }
            col.push(widgets::para_muted(t("otherScopesHint"), dir).into());
        }
        body.push(container(column(col).spacing(8)).padding([10, 16]).width(Length::Fill).align_x(dir.start()).into());
    }
    panel(column(body)).into()
}
