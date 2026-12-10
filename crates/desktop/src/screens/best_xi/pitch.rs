//! The pitches of Best XI and Squad analysis, drawn on a canvas (68 x 100 units, attacking upwards,
//! as PitchLineup.tsx): the line-up's chips, the squad's health chips, and the formation editor
//! with dragging. Always left to right, also in Arabic: a left back stays on the left.

use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, LineDash, Path, Stroke, Text};
use iced::{Color, Element, Font, Length, Point, Rectangle, Renderer, Size, Theme};
use scoutreporter_core::best_xi::formations::{FormationSpot, PITCH_ROWS};
use scoutreporter_core::grades::{GradeTier, grade_for};

use crate::fonts;
use crate::theme::{Colors, alpha, colors};
use crate::widgets::pitch::{W, draw_pitch, fit};

/// Pointer travel (px) before a press counts as a drag rather than a click.
const DRAG_THRESHOLD: f32 = 5.0;
/// How close (pitch units) a drop must be to a spot to land on it.
const SNAP_DISTANCE: f32 = 9.0;

/// Every spot of the tactics pitch.
pub fn all_spots() -> impl Iterator<Item = FormationSpot> {
    PITCH_ROWS.iter().flatten().flatten().copied()
}

fn spot_xy(spot: FormationSpot) -> (f32, f32) {
    let (x, y) = spot.xy();
    (x as f32, y as f32)
}

/// The spot closest to (x, y) in pitch units within the snap distance (never the keeper's or `from`).
pub fn nearest_spot(x: f32, y: f32, from: FormationSpot) -> Option<FormationSpot> {
    let mut best = SNAP_DISTANCE;
    let mut target = None;
    for spot in all_spots() {
        if spot == FormationSpot::GK || spot == from {
            continue;
        }
        let (sx, sy) = spot_xy(spot);
        let d = (sx - x).hypot(sy - y);
        if d < best {
            best = d;
            target = Some(spot);
        }
    }
    target
}

/// The pitch's size for a width (68:100).
pub fn size_for(width: f32) -> (Length, Length) {
    (Length::Fixed(width), Length::Fixed((width * 100.0 / 68.0).round()))
}

fn text(content: impl Into<String>, at: Point, size: f32, font: Font, color: Color) -> Text {
    Text {
        content: content.into(),
        position: at,
        color,
        size: size.into(),
        font,
        align_x: iced::widget::text::Alignment::Center,
        align_y: iced::alignment::Vertical::Center,
        ..Text::default()
    }
}

/// Cut `s` to about `width` px at `size` px (canvas text does not clip), with an ellipsis.
fn fit_text(s: &str, width: f32, size: f32) -> String {
    let max = ((width / (size * 0.56)).floor() as usize).max(2);
    if s.chars().count() <= max { s.to_string() } else { format!("{}\u{2026}", s.chars().take(max - 1).collect::<String>()) }
}

fn grade_colors(c: &Colors, tier: GradeTier) -> crate::theme::Grade {
    match tier {
        GradeTier::S => c.grade_s,
        GradeTier::A => c.grade_a,
        GradeTier::B => c.grade_b,
        GradeTier::C => c.grade_c,
        GradeTier::D => c.grade_d,
        GradeTier::F => c.grade_f,
    }
}

/// A small grade stamp centred at `at`.
fn draw_stamp(frame: &mut Frame, c: &Colors, at: Point, score: f64, h: f32) {
    let g = grade_for(score);
    let col = grade_colors(c, g.tier);
    let w = h * 1.55;
    frame.fill(&Path::rounded_rectangle(Point::new(at.x - w / 2.0, at.y - h / 2.0), Size::new(w, h), 3.0.into()), col.fill);
    let label = g.grade.replace('-', "\u{2212}");
    frame.fill_text(text(label, at, h * 0.68, fonts::CONDENSED_HEAVY, col.ink));
}

fn rect(frame: &mut Frame, at: Point, size: Size, fill: Option<Color>, border: Color, width: f32, dashed: bool) {
    let path = Path::rounded_rectangle(at, size, 3.0.into());
    if let Some(f) = fill {
        frame.fill(&path, f);
    }
    let mut stroke = Stroke::default().with_color(border).with_width(width);
    if dashed {
        stroke.line_dash = LineDash { segments: &[3.0, 2.0], offset: 0 };
    }
    frame.stroke(&path, stroke);
}

fn grass(frame: &mut Frame, bounds: Size) -> (f32, Point) {
    let (scale, o) = fit(bounds);
    draw_pitch(frame, scale, o, alpha(Color::WHITE, 0.55));
    (scale, o)
}

// ---------- the line-up ----------

/// One position of a line-up (PitchLineup.tsx): a last name (None: nobody plays it) and the spot
/// with the score under it.
#[derive(Clone, Debug, PartialEq)]
pub struct LineupEntry {
    pub spot: FormationSpot,
    pub name: Option<String>,
    pub sub: String,
}

pub struct Lineup {
    pub entries: Vec<LineupEntry>,
    pub nobody: String,
}

impl Lineup {
    pub fn view<'a, M: 'a>(self, width: f32) -> Element<'a, M> {
        let (w, h) = size_for(width);
        canvas::Canvas::new(self).width(w).height(h).into()
    }
}

impl<M> canvas::Program<M> for Lineup {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let c = colors(theme);
        let mut frame = Frame::new(renderer, bounds.size());
        let (scale, o) = grass(&mut frame, bounds.size());
        let cw = 0.19 * W * scale;
        let ch = 34.0;
        for e in &self.entries {
            let (x, y) = spot_xy(e.spot);
            let centre = Point::new(o.x + x * scale, o.y + y * scale);
            let tl = Point::new(centre.x - cw / 2.0, centre.y - ch / 2.0);
            let (name, ink, sub_ink) = match &e.name {
                Some(n) => {
                    rect(&mut frame, tl, Size::new(cw, ch), Some(c.surface), c.line, 1.0, false);
                    (n.clone(), c.ink, c.muted)
                }
                None => {
                    rect(&mut frame, tl, Size::new(cw, ch), Some(alpha(c.gold.fill, 0.9)), c.gold.fill, 1.0, true);
                    (self.nobody.clone(), c.gold.ink, c.gold.ink)
                }
            };
            frame.fill_text(text(fit_text(&name, cw - 6.0, 12.0), Point::new(centre.x, centre.y - 7.0), 12.0, fonts::SEMIBOLD, ink));
            frame.fill_text(text(fit_text(&e.sub, cw - 6.0, 11.0), Point::new(centre.x, centre.y + 8.0), 11.0, fonts::REGULAR, sub_ink));
        }
        vec![frame.into_geometry()]
    }
}

// ---------- the squad's health ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Issue {
    High,
    Medium,
}

/// One position on the squad overview's pitch (HealthPitch in SquadOverview.tsx).
#[derive(Clone, Debug, PartialEq)]
pub struct HealthEntry {
    pub spot: FormationSpot,
    /// Last name and score; None: nobody.
    pub player: Option<(String, f64)>,
    pub issue: Option<Issue>,
    pub injured: bool,
    /// Not in the FM starting eleven ("IN").
    pub incoming: bool,
    pub focused: bool,
}

pub struct Health<M> {
    pub entries: Vec<HealthEntry>,
    pub nobody: String,
    pub injured_badge: String,
    pub in_badge: String,
    pub on_click: Box<dyn Fn(usize) -> M>,
}

const HEALTH_H: f32 = 40.0;

impl<M> Health<M> {
    pub fn view<'a>(self, width: f32) -> Element<'a, M>
    where
        M: 'a,
    {
        let (w, h) = size_for(width);
        canvas::Canvas::new(self).width(w).height(h).into()
    }

    fn chip(&self, bounds: Size, i: usize) -> Rectangle {
        let (scale, o) = fit(bounds);
        let (x, y) = spot_xy(self.entries[i].spot);
        let cw = 0.175 * W * scale;
        Rectangle::new(Point::new(o.x + x * scale - cw / 2.0, o.y + y * scale - HEALTH_H / 2.0), Size::new(cw, HEALTH_H))
    }

    fn hit(&self, bounds: Size, at: Point) -> Option<usize> {
        (0..self.entries.len()).find(|&i| self.chip(bounds, i).contains(at))
    }
}

impl<M> canvas::Program<M> for Health<M> {
    type State = ();

    fn update(&self, _: &mut (), event: &canvas::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<M>> {
        let canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event else { return None };
        let at = cursor.position_in(bounds)?;
        self.hit(bounds.size(), at).map(|i| canvas::Action::publish((self.on_click)(i)).and_capture())
    }

    fn draw(&self, _: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let c = colors(theme);
        let mut frame = Frame::new(renderer, bounds.size());
        grass(&mut frame, bounds.size());
        for (i, e) in self.entries.iter().enumerate() {
            let r = self.chip(bounds.size(), i);
            let centre = r.center();
            let (border, width) = match e.issue {
                Some(Issue::High) => (c.red.fill, 2.0),
                Some(Issue::Medium) => (c.gold.fill, 2.0),
                None => (c.line, 1.0),
            };
            if e.focused {
                let o = 3.0;
                rect(&mut frame, Point::new(r.x - o, r.y - o), Size::new(r.width + 2.0 * o, r.height + 2.0 * o), None, Color::WHITE, 2.0, false);
            }
            rect(&mut frame, r.position(), r.size(), Some(c.surface), border, width, e.player.is_none());
            match &e.player {
                Some((name, score)) => {
                    frame.fill_text(text(fit_text(name, r.width - 6.0, 11.0), Point::new(centre.x, r.y + 10.0), 11.0, fonts::SEMIBOLD, c.ink));
                    draw_stamp(&mut frame, c, Point::new(centre.x, r.y + 27.0), *score, 15.0);
                }
                None => {
                    frame.fill_text(text(fit_text(&self.nobody, r.width - 6.0, 11.0), Point::new(centre.x, r.y + 10.0), 11.0, fonts::SEMIBOLD, c.ink));
                    frame.fill_text(text(e.spot.as_str(), Point::new(centre.x, r.y + 27.0), 11.0, fonts::SEMIBOLD, c.muted));
                }
            }
            if let Some(issue) = e.issue {
                let at = Point::new(r.x + r.width, r.y);
                let (fill, ink) = match issue {
                    Issue::High => (c.red.fill, c.red.ink),
                    Issue::Medium => (c.gold.fill, c.gold.ink),
                };
                frame.fill(&Path::circle(at, 8.0), fill);
                frame.fill_text(text("!", at, 11.0, fonts::BOLD, ink));
            }
            if e.injured {
                let at = Point::new(r.x - 4.0, r.y - 6.0);
                frame.fill(&Path::rounded_rectangle(at, Size::new(22.0, 12.0), 3.0.into()), c.red.fill);
                frame.fill_text(text(self.injured_badge.clone(), Point::new(at.x + 11.0, at.y + 6.0), 9.0, fonts::BOLD, c.red.ink));
            }
            if e.incoming {
                let at = Point::new(centre.x - 10.0, r.y + r.height - 6.0);
                frame.fill(&Path::rounded_rectangle(at, Size::new(20.0, 12.0), 3.0.into()), c.accent);
                frame.fill_text(text(self.in_badge.clone(), Point::new(centre.x, at.y + 6.0), 9.0, fonts::BOLD, c.on_accent));
            }
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, _: &(), bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        match cursor.position_in(bounds) {
            Some(at) if self.hit(bounds.size(), at).is_some() => mouse::Interaction::Pointer,
            _ => mouse::Interaction::default(),
        }
    }
}

// ---------- the formation editor ----------

/// What the editor's pitch reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorEvent {
    /// A press and release without dragging, on a position or an empty spot.
    Click(FormationSpot),
    /// A position dropped on another spot.
    Move(FormationSpot, FormationSpot),
    /// Dragging `from`, over `target` if close to one; None when a drag ends without a drop.
    Drag(Option<(FormationSpot, Option<FormationSpot>)>),
}

pub struct Editor<M> {
    /// The formation's spots.
    pub used: Vec<FormationSpot>,
    /// The position picked to move.
    pub selected: Option<FormationSpot>,
    /// The keyboard cursor.
    pub cursor: Option<FormationSpot>,
    pub on_event: Box<dyn Fn(EditorEvent) -> M>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DragState {
    drag: Option<Drag>,
}

#[derive(Clone, Copy, Debug)]
struct Drag {
    spot: FormationSpot,
    start: Point,
    moved: bool,
    /// Pointer position in pitch units.
    x: f32,
    y: f32,
    target: Option<FormationSpot>,
}

/// Chip size as a share of the pitch (16% x 7%).
const EDIT_W: f32 = 0.16;
const EDIT_H: f32 = 0.07;

impl<M> Editor<M> {
    pub fn view<'a>(self, width: f32) -> Element<'a, M>
    where
        M: 'a,
    {
        let (w, h) = size_for(width);
        canvas::Canvas::new(self).width(w).height(h).into()
    }

    fn chip_at(bounds: Size, x: f32, y: f32) -> Rectangle {
        let (scale, o) = fit(bounds);
        let (cw, ch) = (EDIT_W * W * scale, EDIT_H * 100.0 * scale);
        Rectangle::new(Point::new(o.x + x * scale - cw / 2.0, o.y + y * scale - ch / 2.0), Size::new(cw, ch))
    }

    fn hit(&self, bounds: Size, at: Point) -> Option<FormationSpot> {
        all_spots().find(|&s| {
            let (x, y) = spot_xy(s);
            Self::chip_at(bounds, x, y).contains(at)
        })
    }

    fn units(bounds: Size, at: Point) -> (f32, f32) {
        let (scale, o) = fit(bounds);
        ((at.x - o.x) / scale, (at.y - o.y) / scale)
    }
}

impl<M> canvas::Program<M> for Editor<M> {
    type State = DragState;

    fn update(&self, state: &mut DragState, event: &canvas::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<M>> {
        let canvas::Event::Mouse(e) = event else { return None };
        match e {
            mouse::Event::ButtonPressed(mouse::Button::Left) => {
                let at = cursor.position_in(bounds)?;
                let spot = self.hit(bounds.size(), at)?;
                if spot == FormationSpot::GK {
                    return Some(canvas::Action::capture());
                }
                if self.used.contains(&spot) {
                    let (x, y) = spot_xy(spot);
                    state.drag = Some(Drag { spot, start: at, moved: false, x, y, target: None });
                    Some(canvas::Action::capture())
                } else {
                    Some(canvas::Action::publish((self.on_event)(EditorEvent::Click(spot))).and_capture())
                }
            }
            mouse::Event::CursorMoved { .. } => {
                let d = state.drag.as_mut()?;
                let p = cursor.position()?;
                let at = Point::new(p.x - bounds.x, p.y - bounds.y);
                if !d.moved && at.distance(d.start) <= DRAG_THRESHOLD {
                    return None;
                }
                let started = !d.moved;
                d.moved = true;
                let (x, y) = Self::units(bounds.size(), at);
                d.x = x.clamp(0.0, W);
                d.y = y.clamp(0.0, 100.0);
                let target = nearest_spot(x, y, d.spot);
                if started || target != d.target {
                    d.target = target;
                    return Some(canvas::Action::publish((self.on_event)(EditorEvent::Drag(Some((d.spot, target))))));
                }
                Some(canvas::Action::request_redraw())
            }
            mouse::Event::ButtonReleased(mouse::Button::Left) => {
                let d = state.drag.take()?;
                let ev = match (d.moved, d.target) {
                    (false, _) => EditorEvent::Click(d.spot),
                    (true, Some(to)) => EditorEvent::Move(d.spot, to),
                    (true, None) => EditorEvent::Drag(None),
                };
                Some(canvas::Action::publish((self.on_event)(ev)).and_capture())
            }
            _ => None,
        }
    }

    fn draw(&self, state: &DragState, renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let c = colors(theme);
        let mut frame = Frame::new(renderer, bounds.size());
        grass(&mut frame, bounds.size());
        let dragging = state.drag.filter(|d| d.moved);
        let armed = self.selected.is_some() || dragging.is_some();
        let target = dragging.and_then(|d| d.target);
        let mut on_top = None;
        for spot in all_spots() {
            let (x, y) = spot_xy(spot);
            let r = Self::chip_at(bounds.size(), x, y);
            let centre = r.center();
            if self.cursor == Some(spot) {
                let o = 3.0;
                let mut s = Stroke::default().with_color(Color::WHITE).with_width(1.5);
                s.line_dash = LineDash { segments: &[2.0, 2.0], offset: 0 };
                frame.stroke(&Path::rounded_rectangle(Point::new(r.x - o, r.y - o), Size::new(r.width + 2.0 * o, r.height + 2.0 * o), 4.0.into()), s);
            }
            if !self.used.contains(&spot) {
                let is_target = target == Some(spot);
                let (fill, line, ink) = if is_target {
                    (Some(alpha(Color::WHITE, 0.3)), Color::WHITE, Color::WHITE)
                } else if armed {
                    (None, alpha(Color::WHITE, 0.8), alpha(Color::WHITE, 0.9))
                } else {
                    (None, alpha(Color::WHITE, 0.35), alpha(Color::WHITE, 0.45))
                };
                rect(&mut frame, r.position(), r.size(), fill, line, 1.0, true);
                frame.fill_text(text(spot.as_str(), centre, 10.0, fonts::SEMIBOLD, ink));
                continue;
            }
            if dragging.is_some_and(|d| d.spot == spot) {
                on_top = Some(spot);
                continue;
            }
            let selected = self.selected == Some(spot);
            let is_target = target == Some(spot);
            if selected || is_target {
                let o = 2.0;
                rect(&mut frame, Point::new(r.x - o, r.y - o), Size::new(r.width + 2.0 * o, r.height + 2.0 * o), None, Color::WHITE, 2.0, false);
            }
            let (fill, line, ink) = if selected { (c.accent, c.accent, c.on_accent) } else { (c.surface, c.line, c.ink) };
            rect(&mut frame, r.position(), r.size(), Some(fill), line, 1.0, false);
            frame.fill_text(text(spot.as_str(), centre, 12.0, fonts::SEMIBOLD, ink));
        }
        if let (Some(spot), Some(d)) = (on_top, dragging) {
            let r = Self::chip_at(bounds.size(), d.x, d.y);
            rect(&mut frame, r.position(), r.size(), Some(c.accent), c.accent, 1.0, false);
            frame.fill_text(text(spot.as_str(), r.center(), 12.0, fonts::SEMIBOLD, c.on_accent));
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, state: &DragState, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if state.drag.is_some_and(|d| d.moved) {
            return mouse::Interaction::Grabbing;
        }
        let Some(at) = cursor.position_in(bounds) else { return mouse::Interaction::default() };
        match self.hit(bounds.size(), at) {
            Some(FormationSpot::GK) | None => mouse::Interaction::default(),
            Some(s) if self.used.contains(&s) => mouse::Interaction::Grab,
            Some(_) if self.selected.is_some() => mouse::Interaction::Pointer,
            Some(_) => mouse::Interaction::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_snap_to_the_nearest_spot() {
        let (x, y) = spot_xy(FormationSpot::AMC);
        assert_eq!(nearest_spot(x + 2.0, y - 1.0, FormationSpot::STC), Some(FormationSpot::AMC));
        assert_eq!(nearest_spot(x, y, FormationSpot::AMC), nearest_spot(x, y, FormationSpot::AMC).filter(|s| *s != FormationSpot::AMC));
        let (gx, gy) = spot_xy(FormationSpot::GK);
        assert_ne!(nearest_spot(gx, gy, FormationSpot::DC), Some(FormationSpot::GK));
        assert_eq!(all_spots().count(), 24);
    }

    /// A press, a move past the threshold and a release, as the canvas gets them.
    #[test]
    fn dragging_a_position_moves_it_and_a_short_press_picks_it() {
        use canvas::Program;
        use scoutreporter_core::best_xi::formations::default_formation;
        let editor = Editor { used: default_formation().spots.clone(), selected: None, cursor: None, on_event: Box::new(|e| e) };
        let bounds = Rectangle::new(Point::new(100.0, 50.0), Size::new(288.0, 424.0));
        let at = |spot: FormationSpot| {
            let (x, y) = spot_xy(spot);
            let r = Editor::<EditorEvent>::chip_at(bounds.size(), x, y).center();
            mouse::Cursor::Available(Point::new(bounds.x + r.x, bounds.y + r.y))
        };
        let send = |state: &mut DragState, e: mouse::Event, c: mouse::Cursor| {
            editor.update(state, &canvas::Event::Mouse(e), bounds, c).and_then(|a| a.into_inner().0)
        };
        let press = mouse::Event::ButtonPressed(mouse::Button::Left);
        let release = mouse::Event::ButtonReleased(mouse::Button::Left);
        let moved = |c: mouse::Cursor| mouse::Event::CursorMoved { position: c.position().unwrap() };

        let mut state = DragState::default();
        assert_eq!(send(&mut state, press, at(FormationSpot::AMC)), None);
        assert_eq!(send(&mut state, moved(at(FormationSpot::STCL)), at(FormationSpot::STCL)), Some(EditorEvent::Drag(Some((FormationSpot::AMC, Some(FormationSpot::STCL))))));
        assert_eq!(send(&mut state, release, at(FormationSpot::STCL)), Some(EditorEvent::Move(FormationSpot::AMC, FormationSpot::STCL)));

        // A press and release in place is a click; the keeper does not move; an empty spot is a click.
        let mut state = DragState::default();
        send(&mut state, press, at(FormationSpot::DR));
        assert_eq!(send(&mut state, release, at(FormationSpot::DR)), Some(EditorEvent::Click(FormationSpot::DR)));
        assert_eq!(send(&mut state, press, at(FormationSpot::GK)), None);
        assert_eq!(send(&mut state, release, at(FormationSpot::GK)), None);
        assert_eq!(send(&mut state, press, at(FormationSpot::MC)), Some(EditorEvent::Click(FormationSpot::MC)));
    }
}
