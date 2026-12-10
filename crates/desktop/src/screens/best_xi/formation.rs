//! Formation setup like FM's tactics screen (FormationEditor.tsx and useSavedFormations.ts): start
//! from a preset or a saved formation, move positions between the pitch's spots (drag, or click a
//! position and then a spot; onto another position the two swap), choose the role each is scored
//! on, and save the result under a name. Used by Best XI and Squad analysis.
//!
//! Keyboard: arrows move a cursor over the spots, Enter or Space picks the position under it (or
//! moves the picked one there), Escape cancels.

use std::fmt;

use iced::keyboard::Key;
use iced::keyboard::key::Named;
use iced::widget::{column, container, pick_list, text, text_input};
use iced::{Alignment, Element, Length};
use scoutreporter_core::best_xi::formations::{Formation, FormationSpot, PITCH_ROWS, find_formation, formation, formations, is_valid_formation, slot_label};
use scoutreporter_core::best_xi::roles::{AUTO, SlotSetting, resolve_role, settings_for, sort_settings};
use scoutreporter_core::weights::WeightProfile;
use serde::Serialize;

use super::menu::{self, MenuEvent, Row};
use super::pitch::{self, EditorEvent};
use super::profiles::{profile_name, role_name};
use super::ui::{self, ltr};
use crate::ctx::Ctx;
use crate::icons::Icon;
use crate::fonts;
use crate::i18n::s;
use crate::store::keys;
use crate::theme;
use crate::widgets::button::{Kind, Size};
use crate::widgets::rich;

// ---------- saved formations ("savedFormations": [{ id, name, spots: ["GK", ...] }]) ----------

/// The saved formations in a stored value; entries that are not valid formations are skipped.
pub fn parse_saved(raw: Option<&str>) -> Vec<Formation> {
    let Some(list) = raw.and_then(|r| serde_json::from_str::<serde_json::Value>(r).ok()) else { return Vec::new() };
    let Some(list) = list.as_array() else { return Vec::new() };
    list.iter()
        .filter_map(|x| {
            let id = x.get("id")?.as_str()?;
            let name = x.get("name")?.as_str()?;
            let spots: Option<Vec<FormationSpot>> = x.get("spots")?.as_array()?.iter().map(|s| s.as_str().and_then(FormationSpot::parse)).collect();
            let spots = spots?;
            if !is_valid_formation(&spots) {
                return None;
            }
            let codes: Vec<&str> = spots.iter().map(|s| s.as_str()).collect();
            Some(formation(id, name, &codes.join(" ")))
        })
        .collect()
}

#[derive(Serialize)]
struct Stored<'a> {
    id: &'a str,
    name: &'a str,
    spots: &'a [FormationSpot],
}

pub fn serialize_saved(list: &[Formation]) -> String {
    let stored: Vec<Stored> = list.iter().map(|f| Stored { id: &f.id, name: &f.name, spots: &f.spots }).collect();
    serde_json::to_string(&stored).unwrap_or_else(|_| "[]".into())
}

/// `Date.now().toString(36)`.
fn now_base36() -> String {
    let mut n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();
    loop {
        out.push(DIGITS[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// `list` with `spots` saved under `name`; one with the same name (ignoring case) is replaced.
pub fn with_saved(list: &[Formation], name: &str, spots: &[FormationSpot]) -> (Vec<Formation>, Formation) {
    let trimmed = name.trim();
    let existing = list.iter().find(|f| f.name.to_lowercase() == trimmed.to_lowercase());
    let id = existing.map_or_else(|| format!("saved-{}", now_base36()), |e| e.id.clone());
    let codes: Vec<&str> = spots.iter().map(|s| s.as_str()).collect();
    let f = formation(&id, trimmed, &codes.join(" "));
    let next = match existing {
        Some(e) => list.iter().map(|x| if x.id == e.id { f.clone() } else { x.clone() }).collect(),
        None => list.iter().cloned().chain(std::iter::once(f.clone())).collect(),
    };
    (next, f)
}

fn saved(ctx: &Ctx) -> Vec<Formation> {
    parse_saved(ctx.store.get(keys::SAVED_FORMATIONS))
}

/// The formation list as FormationEditor.tsx's select has it: "Custom" when the formation is none
/// of the others, "Your formations", then "FM presets". With the current item's index and label.
fn menu_rows(ctx: &Ctx, spots: &[FormationSpot]) -> (Vec<Row<String>>, Option<usize>, String) {
    let tr = &ctx.tr;
    let saved = saved(ctx);
    let current = find_formation(spots, formations()).or_else(|| find_formation(spots, &saved)).cloned();
    let mut rows = Vec::new();
    if current.is_none() {
        rows.push(Row::Item("custom".to_string(), tr.t("bestXi.formation.custom")));
    }
    if !saved.is_empty() {
        rows.push(Row::Heading(tr.t("bestXi.formation.yours")));
        rows.extend(saved.iter().map(|f| Row::Item(f.id.clone(), f.name.clone())));
    }
    rows.push(Row::Heading(tr.t("bestXi.formation.presets")));
    rows.extend(formations().iter().map(|f| Row::Item(f.id.clone(), f.name.clone())));
    let id = current.as_ref().map_or("custom", |f| f.id.as_str());
    let index = menu::items(&rows).position(|(v, _)| v == id);
    let label = current.map_or_else(|| tr.t("bestXi.formation.custom"), |f| f.name);
    (rows, index, label)
}

// ---------- moves ----------

/// `slots` with the position at `from` moved to `to` (keeping its role); onto another position the
/// two swap. None when nothing moves.
pub fn move_spot(slots: &[SlotSetting], from: FormationSpot, to: FormationSpot) -> Option<Vec<SlotSetting>> {
    if from == to || to == FormationSpot::GK || from == FormationSpot::GK {
        return None;
    }
    let place = |s: &SlotSetting, spot: FormationSpot| SlotSetting { spot, slot: spot.slot(), role: s.role.clone() };
    let moved: Vec<SlotSetting> = slots.iter().map(|s| if s.spot == from { place(s, to) } else if s.spot == to { place(s, from) } else { s.clone() }).collect();
    Some(sort_settings(&moved))
}

/// Where a spot is on the tactics grid: (row from the front, lane from the left).
fn grid(spot: FormationSpot) -> (usize, usize) {
    for (r, row) in PITCH_ROWS.iter().enumerate() {
        if let Some(l) = row.iter().position(|s| *s == Some(spot)) {
            return (r, l);
        }
    }
    (0, 0)
}

/// The next spot from `from` one step in a direction (dr, dl), skipping holes in the grid; on a
/// row with a hole in the lane, the nearest lane of that row.
pub fn step(from: FormationSpot, dr: i32, dl: i32) -> FormationSpot {
    let (r, l) = grid(from);
    if dl != 0 {
        let mut lane = l as i32 + dl;
        while (0..5).contains(&lane) {
            if let Some(s) = PITCH_ROWS[r][lane as usize] {
                return s;
            }
            lane += dl;
        }
        return from;
    }
    let row = r as i32 + dr;
    if !(0..6).contains(&row) {
        return from;
    }
    let row = &PITCH_ROWS[row as usize];
    (0..5).filter_map(|lane| row[lane].map(|s| (lane.abs_diff(l), s))).min_by_key(|(d, _)| *d).map_or(from, |(_, s)| s)
}

// ---------- the editor ----------

/// A formation in the list: a preset, a saved one, or "Custom".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub id: String,
    pub label: String,
}

impl fmt::Display for Choice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Editor {
    picked: Option<FormationSpot>,
    /// The keyboard cursor.
    cursor: Option<FormationSpot>,
    /// While dragging: the position and the spot it would land on.
    dragging: Option<(FormationSpot, Option<FormationSpot>)>,
    name: String,
    /// The formation list is open, with this item highlighted.
    menu: Option<usize>,
}

#[derive(Clone, Debug)]
pub enum Msg {
    /// The formation list.
    Menu(MenuEvent),
    Pitch(EditorEvent),
    Name(String),
    Save,
    Delete(String),
    Role(FormationSpot, Choice),
    GoPlayers,
}

/// What an editor message changes for the screen.
pub enum Change {
    None,
    Slots(Vec<SlotSetting>),
    GoPlayers,
    /// Scroll the formation list to this offset (`menu::LIST_ID`).
    ScrollMenu(f32),
}

impl Change {
    /// The scroll of `ScrollMenu` as a task.
    pub fn scroll_task<T: Send + 'static>(y: f32) -> iced::Task<T> {
        iced::widget::operation::scroll_to(iced::widget::Id::new(menu::LIST_ID), iced::widget::operation::AbsoluteOffset { x: None, y: Some(y) })
    }
}

impl Editor {
    fn selected(&self, slots: &[SlotSetting]) -> Option<FormationSpot> {
        self.picked.filter(|p| slots.iter().any(|s| s.spot == *p))
    }

    /// A click on a spot: pick a position, move the picked one there, or put it down again.
    fn click(&mut self, spot: FormationSpot, slots: &[SlotSetting]) -> Change {
        if spot == FormationSpot::GK {
            return Change::None;
        }
        let selected = self.selected(slots);
        match selected {
            Some(sel) if sel != spot => {
                self.picked = None;
                move_spot(slots, sel, spot).map_or(Change::None, Change::Slots)
            }
            _ if slots.iter().any(|s| s.spot == spot) => {
                self.picked = if selected == Some(spot) { None } else { Some(spot) };
                Change::None
            }
            _ => Change::None,
        }
    }

    /// Start from a preset or saved formation ("custom" and unknown ids change nothing).
    fn choose(&mut self, id: &str, ctx: &Ctx) -> Change {
        let f = formations().iter().find(|f| f.id == id).cloned().or_else(|| saved(ctx).into_iter().find(|f| f.id == id));
        match f {
            Some(f) => {
                self.picked = None;
                Change::Slots(settings_for(&f.spots))
            }
            None => Change::None,
        }
    }

    /// Pick item `index` of the formation list and close it.
    fn pick(&mut self, index: usize, slots: &[SlotSetting], ctx: &Ctx) -> Change {
        self.menu = None;
        let spots: Vec<FormationSpot> = slots.iter().map(|s| s.spot).collect();
        let (rows, ..) = menu_rows(ctx, &spots);
        match menu::items(&rows).nth(index) {
            Some((id, _)) => self.choose(&id.clone(), ctx),
            None => Change::None,
        }
    }

    pub fn update(&mut self, msg: Msg, slots: &[SlotSetting], ctx: &mut Ctx) -> Change {
        match msg {
            Msg::Menu(MenuEvent::Toggle) if self.menu.is_some() => {
                self.menu = None;
                Change::None
            }
            Msg::Menu(MenuEvent::Toggle) => {
                let spots: Vec<FormationSpot> = slots.iter().map(|s| s.spot).collect();
                let (rows, current, _) = menu_rows(ctx, &spots);
                let at = current.unwrap_or(0);
                self.menu = Some(at);
                Change::ScrollMenu(menu::offset_of(&rows, at))
            }
            Msg::Menu(MenuEvent::Dismiss) => {
                self.menu = None;
                Change::None
            }
            Msg::Menu(MenuEvent::Hover(i)) => {
                if self.menu.is_some() {
                    self.menu = Some(i);
                }
                Change::None
            }
            Msg::Menu(MenuEvent::Pick(i)) => self.pick(i, slots, ctx),
            Msg::Pitch(ev) => {
                self.cursor = None;
                match ev {
                    EditorEvent::Click(spot) => {
                        self.dragging = None;
                        self.click(spot, slots)
                    }
                    EditorEvent::Move(from, to) => {
                        self.dragging = None;
                        self.picked = None;
                        move_spot(slots, from, to).map_or(Change::None, Change::Slots)
                    }
                    EditorEvent::Drag(d) => {
                        self.dragging = d;
                        Change::None
                    }
                }
            }
            Msg::Name(n) => {
                self.name = n.chars().take(40).collect();
                Change::None
            }
            Msg::Save => {
                if self.name.trim().is_empty() {
                    return Change::None;
                }
                let spots: Vec<FormationSpot> = slots.iter().map(|s| s.spot).collect();
                let (next, _) = with_saved(&saved(ctx), &self.name, &spots);
                ctx.store.set(keys::SAVED_FORMATIONS, serialize_saved(&next));
                self.name.clear();
                Change::None
            }
            Msg::Delete(id) => {
                let next: Vec<Formation> = saved(ctx).into_iter().filter(|f| f.id != id).collect();
                ctx.store.set(keys::SAVED_FORMATIONS, serialize_saved(&next));
                Change::None
            }
            Msg::Role(spot, c) => Change::Slots(slots.iter().map(|x| if x.spot == spot { SlotSetting { role: c.id.clone(), ..x.clone() } } else { x.clone() }).collect()),
            Msg::GoPlayers => Change::GoPlayers,
        }
    }

    /// Keys no text field took. None when the key is not the editor's. While the formation list is
    /// open the keys are the list's.
    pub fn key(&mut self, key: &Key, slots: &[SlotSetting], ctx: &Ctx) -> Option<Change> {
        let Key::Named(named) = key else { return None };
        if let Some(at) = self.menu {
            let spots: Vec<FormationSpot> = slots.iter().map(|s| s.spot).collect();
            let (rows, ..) = menu_rows(ctx, &spots);
            return Some(match menu::key(*named, at, menu::items(&rows).count()) {
                menu::Key::To(next) => {
                    self.menu = Some(next);
                    Change::ScrollMenu(menu::offset_of(&rows, next))
                }
                menu::Key::Pick => self.pick(at, slots, ctx),
                menu::Key::Close => {
                    self.menu = None;
                    Change::None
                }
                menu::Key::Ignore => Change::None,
            });
        }
        self.pitch_key(key, slots)
    }

    /// The pitch's keys: arrows move the cursor, Enter or Space picks or moves, Escape cancels.
    fn pitch_key(&mut self, key: &Key, slots: &[SlotSetting]) -> Option<Change> {
        let Key::Named(named) = key else { return None };
        let (dr, dl) = match named {
            Named::ArrowUp => (-1, 0),
            Named::ArrowDown => (1, 0),
            Named::ArrowLeft => (0, -1),
            Named::ArrowRight => (0, 1),
            Named::Enter | Named::Space => {
                let spot = self.cursor?;
                return Some(self.click(spot, slots));
            }
            Named::Escape => {
                let had = self.picked.is_some() || self.cursor.is_some();
                self.picked = None;
                self.cursor = None;
                return had.then_some(Change::None);
            }
            _ => return None,
        };
        self.cursor = Some(match self.cursor {
            None => self.selected(slots).or_else(|| slots.iter().map(|s| s.spot).find(|s| *s != FormationSpot::GK)).unwrap_or(FormationSpot::DC),
            Some(c) => step(c, dr, dl),
        });
        Some(Change::None)
    }

    pub fn view<'a, M: Clone + 'static>(&'a self, ctx: &'a Ctx, slots: &'a [SlotSetting], profiles: &'a [WeightProfile], wrap: fn(Msg) -> M, width: f32) -> Element<'a, M> {
        let tr = &ctx.tr;
        let dir = ctx.dir;
        let saved = saved(ctx);
        let spots: Vec<FormationSpot> = slots.iter().map(|s| s.spot).collect();
        let selected = self.selected(slots);
        let preset = find_formation(&spots, formations());
        let saved_match = find_formation(&spots, &saved).cloned();

        let (rows, _, label) = menu_rows(ctx, &spots);
        let list = menu::view(&rows, label, self.menu, move |e| wrap(Msg::Menu(e)), dir);

        // Hover titles as FormationEditor.tsx's buttons have them (none while dragging).
        let titles: Vec<(FormationSpot, String)> = if self.dragging.is_some() {
            Vec::new()
        } else {
            pitch::all_spots()
                .map(|spot| {
                    let position = s(slot_label(spot.slot()));
                    let title = if spot == FormationSpot::GK && spots.contains(&spot) {
                        tr.t("bestXi.formation.keeperStays")
                    } else if spots.contains(&spot) {
                        tr.f("bestXi.formation.dragTitle", &[("position", position)])
                    } else if let Some(sel) = selected {
                        tr.f("bestXi.formation.moveHere", &[("from", s(sel.as_str()))])
                    } else {
                        spot.as_str().to_string()
                    };
                    (spot, title)
                })
                .collect()
        };
        let board = pitch::Editor { used: spots.clone(), selected, cursor: self.cursor, on_event: Box::new(move |e| wrap(Msg::Pitch(e))) }.view(width, titles);

        let hint = match (self.dragging, selected) {
            (Some((from, Some(to))), _) if spots.contains(&to) => tr.f("bestXi.formation.hint.dropSwap", &[("from", s(from.as_str())), ("to", s(to.as_str()))]),
            (Some((from, Some(to))), _) => tr.f("bestXi.formation.hint.dropMove", &[("from", s(from.as_str())), ("to", s(to.as_str()))]),
            (Some((_, None)), _) => tr.t("bestXi.formation.hint.dropCancel"),
            (None, Some(sel)) => tr.f("bestXi.formation.hint.moving", &[("spot", s(sel.as_str()))]),
            (None, None) => tr.t("bestXi.formation.hint.idle"),
        };

        let save_row: Element<'a, M> = match &saved_match {
            Some(f) => container(ui::icon_button(Icon::Trash, tr.f("bestXi.formation.delete", &[("name", s(f.name.clone()))]), Kind::Red, Size::Sm, dir).on_press(wrap(Msg::Delete(f.id.clone()))))
                .width(Length::Fill)
                .align_x(dir.start())
                .into(),
            None => {
                let placeholder = match preset {
                    Some(p) => tr.f("bestXi.formation.myPlaceholder", &[("formation", s(p.name.split(' ').next().unwrap_or(&p.name)))]),
                    None => tr.t("bestXi.formation.namePlaceholder"),
                };
                let input = text_input(&placeholder, &self.name)
                    .on_input(move |v| wrap(Msg::Name(v)))
                    .on_submit(wrap(Msg::Save))
                    .size(theme::SMALL)
                    .padding([6, 8])
                    .width(Length::Fill)
                    .style(theme::field);
                let mut save = ui::icon_button(Icon::Save, tr.t("bestXi.formation.save"), Kind::Outline, Size::Sm, dir);
                if !self.name.trim().is_empty() {
                    save = save.on_press(wrap(Msg::Save));
                }
                dir.row([input.into(), save.into()]).spacing(8).align_y(Alignment::Center).into()
            }
        };

        // Position and the role it is scored as.
        let head = dir
            .row([
                text(tr.t("fm.terms.position")).size(theme::TINY).style(theme::muted).width(Length::Fixed(96.0)).align_x(dir.text_start()).into(),
                text(tr.t("bestXi.formation.scoredAs")).size(theme::TINY).style(theme::muted).width(Length::Fill).align_x(dir.text_start()).into(),
            ])
            .spacing(8);
        let mut roles = column![head].spacing(4).width(Length::Fill);
        for sl in slots {
            let auto = resolve_role(sl.slot, AUTO, profiles);
            let missing = sl.role != AUTO && !profiles.iter().any(|p| p.id == sl.role);
            let mut options = vec![Choice { id: AUTO.into(), label: tr.f("bestXi.formation.auto", &[("role", s(role_name(tr, &auto)))]) }];
            options.extend(profiles.iter().map(|p| Choice { id: p.id.clone(), label: profile_name(tr, p) }));
            let value = if missing { AUTO } else { sl.role.as_str() };
            let chosen = options.iter().find(|o| o.id == value).cloned();
            let spot = sl.spot;
            let label: Element<'a, M> = dir
                .row([
                    text(spot.as_str()).size(theme::SM).font(fonts::SEMIBOLD).into(),
                    text(ltr(slot_label(sl.slot), dir)).size(theme::TINY).style(theme::muted).into(),
                ])
                .spacing(4)
                .align_y(Alignment::Center)
                .width(Length::Fixed(96.0))
                .into();
            let select = pick_list(options, chosen, move |c| wrap(Msg::Role(spot, c)))
                .text_size(theme::SMALL)
                .padding([5, 8])
                .width(Length::Fill)
                .style(theme::select)
                .menu_style(theme::menu);
            roles = roles.push(dir.row([label, select.into()]).spacing(8).align_y(Alignment::Center));
        }

        column![
            ui::labelled(tr.t("fm.terms.formation"), list, dir),
            container(board).width(Length::Fill).center_x(Length::Fill).padding([12, 0]).align_y(Alignment::Start),
            ui::muted_line(hint, theme::TINY, dir),
            save_row,
            roles,
            rich::muted(tr.parts("bestXi.formation.rolesFrom", &[]), vec![("link", wrap(Msg::GoPlayers))], ctx.colors(), theme::TINY, dir),
        ]
        .spacing(10)
        .width(Length::Fill)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scoutreporter_core::best_xi::formations::default_formation;

    #[test]
    fn saved_formations_round_trip_and_validate() {
        let raw = r#"[{"id":"saved-a","name":"Mine","spots":["GK","DR","DCR","DCL","DL","DMCR","DMCL","AMR","AMC","AML","STC"]},
            {"id":"bad","name":"Ten","spots":["GK","DR"]},{"id":3}]"#;
        let list = parse_saved(Some(raw));
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Mine");
        let back = serialize_saved(&list);
        assert!(back.starts_with(r#"[{"id":"saved-a","name":"Mine","spots":["GK","#), "{back}");
        assert_eq!(parse_saved(Some(&back)), list);
        let (next, f) = with_saved(&list, " mine ", &list[0].spots);
        assert_eq!((next.len(), f.id.as_str(), f.name.as_str()), (1, "saved-a", "mine"));
        let (next, f) = with_saved(&list, "Other", &list[0].spots);
        assert_eq!(next.len(), 2);
        assert!(f.id.starts_with("saved-"));
    }

    #[test]
    fn moves_swap_and_keep_roles() {
        let mut slots = settings_for(&default_formation().spots);
        slots[10].role = "fm27-9".into();
        assert!(move_spot(&slots, FormationSpot::GK, FormationSpot::DC).is_none());
        let moved = move_spot(&slots, FormationSpot::STC, FormationSpot::STCL).unwrap();
        let st = moved.iter().find(|s| s.spot == FormationSpot::STCL).unwrap();
        assert_eq!(st.role, "fm27-9");
        // Onto another position: the two swap.
        let swapped = move_spot(&slots, FormationSpot::AMC, FormationSpot::STC).unwrap();
        let spots: Vec<FormationSpot> = swapped.iter().map(|s| s.spot).collect();
        assert_eq!(spots.len(), 11);
        assert_eq!(swapped.iter().find(|s| s.spot == FormationSpot::STC).unwrap().role, "auto");
    }

    #[test]
    fn keyboard_steps_over_the_grid() {
        assert_eq!(step(FormationSpot::DC, 0, -1), FormationSpot::DCL);
        assert_eq!(step(FormationSpot::DL, 0, -1), FormationSpot::DL);
        assert_eq!(step(FormationSpot::AML, -1, 0), FormationSpot::STCL);
        assert_eq!(step(FormationSpot::DCL, 1, 0), FormationSpot::GK);
        assert_eq!(step(FormationSpot::STC, -1, 0), FormationSpot::STC);
    }

    #[test]
    fn click_then_click_moves_and_escape_cancels() {
        let slots = settings_for(&default_formation().spots);
        let mut e = Editor::default();
        assert!(matches!(e.click(FormationSpot::AMC, &slots), Change::None));
        assert_eq!(e.selected(&slots), Some(FormationSpot::AMC));
        let Change::Slots(next) = e.click(FormationSpot::MC, &slots) else { panic!("moved") };
        assert!(next.iter().any(|s| s.spot == FormationSpot::MC));
        assert!(!next.iter().any(|s| s.spot == FormationSpot::AMC));
        // Keyboard: arrows put a cursor on a position, Enter picks it, Escape drops it.
        assert!(e.pitch_key(&Key::Named(Named::ArrowUp), &slots).is_some());
        assert!(e.cursor.is_some());
        e.cursor = Some(FormationSpot::AMC);
        e.pitch_key(&Key::Named(Named::Enter), &slots);
        assert_eq!(e.selected(&slots), Some(FormationSpot::AMC));
        e.pitch_key(&Key::Named(Named::Escape), &slots);
        assert_eq!(e.selected(&slots), None);
    }
}
