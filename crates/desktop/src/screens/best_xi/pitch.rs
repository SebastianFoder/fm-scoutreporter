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
    let s = pixel_size(width);
    (Length::Fixed(s.width), Length::Fixed(s.height))
}

fn pixel_size(width: f32) -> Size {
    Size::new(width, (width * 100.0 / 68.0).round())
}

/// `canvas` (`size` px) with a hover title over each chip (rectangles in the canvas's coordinates):
/// empty boxes with a tooltip, stacked over the canvas. They take no clicks, so the canvas under
/// them still gets every press and drag.
fn with_titles<'a, M: 'a>(canvas: Element<'a, M>, size: Size, chips: Vec<(Rectangle, String)>) -> Element<'a, M> {
    if chips.is_empty() {
        return canvas;
    }
    let mut layers = vec![canvas];
    for (r, title) in chips {
        let spot = iced::widget::space().width(r.width).height(r.height);
        layers.push(iced::widget::pin(crate::widgets::tip(spot, title, iced::widget::tooltip::Position::Bottom)).x(r.x).y(r.y).into());
    }
    iced::widget::Stack::with_children(layers).width(size.width).height(size.height).into()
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
    /// The hover title ("Harry Kane, STC (Striker), 16.1").
    pub title: String,
}

pub struct Lineup {
    pub entries: Vec<LineupEntry>,
    pub nobody: String,
}

const LINEUP_CHIP_H: f32 = 34.0;

impl Lineup {
    pub fn view<'a, M: 'a>(mut self, width: f32) -> Element<'a, M> {
        let size = pixel_size(width);
        let chips = (0..self.entries.len()).map(|i| (Self::chip(size, self.entries[i].spot), std::mem::take(&mut self.entries[i].title))).collect();
        with_titles(canvas::Canvas::new(self).width(size.width).height(size.height).into(), size, chips)
    }

    fn chip(bounds: Size, spot: FormationSpot) -> Rectangle {
        let (scale, o) = fit(bounds);
        let (x, y) = spot_xy(spot);
        let cw = 0.19 * W * scale;
        Rectangle::new(Point::new(o.x + x * scale - cw / 2.0, o.y + y * scale - LINEUP_CHIP_H / 2.0), Size::new(cw, LINEUP_CHIP_H))
    }
}

impl<M> canvas::Program<M> for Lineup {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let c = colors(theme);
        let mut frame = Frame::new(renderer, bounds.size());
        grass(&mut frame, bounds.size());
        for e in &self.entries {
            let r = Self::chip(bounds.size(), e.spot);
            let (centre, tl, cw, ch) = (r.center(), r.position(), r.width, r.height);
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
    /// The hover title ("DCL: Messi Enow, 15.6 worth watching").
    pub title: String,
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
    pub fn view<'a>(mut self, width: f32) -> Element<'a, M>
    where
        M: 'a,
    {
        let size = pixel_size(width);
        let chips = (0..self.entries.len()).map(|i| (self.chip(size, i), std::mem::take(&mut self.entries[i].title))).collect();
        with_titles(canvas::Canvas::new(self).width(size.width).height(size.height).into(), size, chips)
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

/// Lucide's circle-alert and triangle-alert (24 x 24 units), `size` px wide, centred at `at`.
fn draw_alert(frame: &mut Frame, at: Point, size: f32, triangle: bool, ink: Color) {
    let k = size / 24.0;
    let p = |x: f32, y: f32| Point::new(at.x + (x - 12.0) * k, at.y + (y - 12.0) * k);
    let stroke = Stroke { line_cap: canvas::LineCap::Round, line_join: canvas::LineJoin::Round, ..Stroke::default().with_color(ink).with_width(2.0 * k) };
    let (mark, dot) = if triangle {
        let outline = Path::new(|b| {
            b.move_to(p(10.27, 4.0));
            b.line_to(p(2.27, 18.0));
            b.quadratic_curve_to(p(1.6, 21.0), p(4.0, 21.0));
            b.line_to(p(20.0, 21.0));
            b.quadratic_curve_to(p(22.4, 21.0), p(21.73, 18.0));
            b.line_to(p(13.73, 4.0));
            b.quadratic_curve_to(p(12.0, 1.5), p(10.27, 4.0));
            b.close();
        });
        frame.stroke(&outline, stroke);
        ((9.0, 13.0), 17.0)
    } else {
        frame.stroke(&Path::circle(at, 10.0 * k), stroke);
        ((8.0, 12.0), 16.0)
    };
    frame.stroke(&Path::line(p(12.0, mark.0), p(12.0, mark.1)), stroke);
    frame.stroke(&Path::line(p(12.0, dot), p(12.01, dot)), stroke);
}

impl<M> canvas::Program<M> for Health<M> {
    /// The chip under the pointer.
    type State = Option<usize>;

    fn update(&self, hovered: &mut Option<usize>, event: &canvas::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<M>> {
        let canvas::Event::Mouse(e) = event else { return None };
        let over = cursor.position_in(bounds).and_then(|at| self.hit(bounds.size(), at));
        match e {
            mouse::Event::ButtonPressed(mouse::Button::Left) => over.map(|i| canvas::Action::publish((self.on_click)(i)).and_capture()),
            _ if over != *hovered => {
                *hovered = over;
                Some(canvas::Action::request_redraw())
            }
            _ => None,
        }
    }

    fn draw(&self, hovered: &Option<usize>, renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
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
            } else if *hovered == Some(i) {
                let o = 2.0;
                rect(&mut frame, Point::new(r.x - o, r.y - o), Size::new(r.width + 2.0 * o, r.height + 2.0 * o), None, alpha(Color::WHITE, 0.7), 1.0, false);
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
                // A 16 px disc 6 px past the top right corner, with the legend's icon.
                let at = Point::new(r.x + r.width - 2.0, r.y + 2.0);
                let (fill, ink) = match issue {
                    Issue::High => (c.red.fill, c.red.ink),
                    Issue::Medium => (c.gold.fill, c.gold.ink),
                };
                frame.fill(&Path::circle(at, 8.0), fill);
                match issue {
                    Issue::High => draw_alert(&mut frame, at, 12.0, false, ink),
                    Issue::Medium => draw_alert(&mut frame, Point::new(at.x, at.y - 0.5), 10.0, true, ink),
                }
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

    fn mouse_interaction(&self, _: &Option<usize>, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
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
    /// The editor `width` px wide, with a hover title per spot (none while dragging).
    pub fn view<'a>(self, width: f32, titles: Vec<(FormationSpot, String)>) -> Element<'a, M>
    where
        M: 'a,
    {
        let size = pixel_size(width);
        let chips = titles
            .into_iter()
            .map(|(spot, t)| {
                let (x, y) = spot_xy(spot);
                (Self::chip_at(size, x, y), t)
            })
            .collect();
        with_titles(canvas::Canvas::new(self).width(size.width).height(size.height).into(), size, chips)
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

    /// A drag follows the pointer anywhere in the window (Windows keeps sending the moves and the
    /// release while the button is down, also outside the window), as the website's pointer
    /// capture does. Off the pitch nothing is under it, so a release there puts the position back.
    /// When the window loses focus mid-drag (no release will come) the drag is dropped.
    fn update(&self, state: &mut DragState, event: &canvas::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<M>> {
        let publish = |ev: EditorEvent| canvas::Action::publish((self.on_event)(ev));
        // Drop a drag whose release never came; says so if it had started.
        let cancel = |state: &mut DragState| state.drag.take().filter(|d| d.moved).map(|_| publish(EditorEvent::Drag(None)));
        let e = match event {
            canvas::Event::Mouse(e) => e,
            canvas::Event::Window(iced::window::Event::Unfocused) => return cancel(state),
            _ => return None,
        };
        match e {
            mouse::Event::ButtonPressed(mouse::Button::Left) => {
                let stale = cancel(state);
                let Some(at) = cursor.position_in(bounds) else { return stale };
                let Some(spot) = self.hit(bounds.size(), at) else { return stale };
                if spot == FormationSpot::GK {
                    return Some(stale.unwrap_or_else(canvas::Action::capture).and_capture());
                }
                if self.used.contains(&spot) {
                    let (x, y) = spot_xy(spot);
                    state.drag = Some(Drag { spot, start: at, moved: false, x, y, target: None });
                    Some(stale.unwrap_or_else(canvas::Action::capture).and_capture())
                } else {
                    Some(publish(EditorEvent::Click(spot)).and_capture())
                }
            }
            mouse::Event::CursorMoved { .. } => {
                let d = state.drag.as_mut()?;
                // Over the app's header the page's scrollable lets the cursor "levitate"; it still says where it is.
                let p = cursor.land().position()?;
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
                    return Some(publish(EditorEvent::Drag(Some((d.spot, target)))));
                }
                Some(canvas::Action::request_redraw())
            }
            // Out of the window: nothing is under the pointer until it comes back.
            mouse::Event::CursorLeft => {
                let d = state.drag.as_mut().filter(|d| d.moved && d.target.is_some())?;
                d.target = None;
                Some(publish(EditorEvent::Drag(Some((d.spot, None)))))
            }
            mouse::Event::ButtonReleased(mouse::Button::Left) => {
                let d = state.drag.take()?;
                let ev = match (d.moved, d.target) {
                    (false, _) => EditorEvent::Click(d.spot),
                    (true, Some(to)) => EditorEvent::Move(d.spot, to),
                    (true, None) => EditorEvent::Drag(None),
                };
                Some(publish(ev).and_capture())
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

    /// The editor in a page scrolled by nothing, at (100, 50), with its drag state.
    struct Rig {
        editor: Editor<EditorEvent>,
        bounds: Rectangle,
        state: DragState,
    }

    impl Rig {
        fn new() -> Self {
            use scoutreporter_core::best_xi::formations::default_formation;
            let editor = Editor { used: default_formation().spots.clone(), selected: None, cursor: None, on_event: Box::new(|e| e) };
            Rig { editor, bounds: Rectangle::new(Point::new(100.0, 50.0), Size::new(288.0, 424.0)), state: DragState::default() }
        }

        /// A spot's centre in window coordinates.
        fn at(&self, spot: FormationSpot) -> Point {
            let (x, y) = spot_xy(spot);
            let r = Editor::<EditorEvent>::chip_at(self.bounds.size(), x, y).center();
            Point::new(self.bounds.x + r.x, self.bounds.y + r.y)
        }

        fn send(&mut self, event: canvas::Event, cursor: mouse::Cursor) -> Option<EditorEvent> {
            use canvas::Program;
            self.editor.update(&mut self.state, &event, self.bounds, cursor).and_then(|a| a.into_inner().0)
        }

        fn mouse(&mut self, e: mouse::Event, cursor: mouse::Cursor) -> Option<EditorEvent> {
            self.send(canvas::Event::Mouse(e), cursor)
        }

        fn press(&mut self, p: Point) -> Option<EditorEvent> {
            self.mouse(mouse::Event::ButtonPressed(mouse::Button::Left), mouse::Cursor::Available(p))
        }

        fn move_to(&mut self, cursor: mouse::Cursor) -> Option<EditorEvent> {
            let position = cursor.land().position().unwrap_or(Point::ORIGIN);
            self.mouse(mouse::Event::CursorMoved { position }, cursor)
        }

        fn release(&mut self, cursor: mouse::Cursor) -> Option<EditorEvent> {
            self.mouse(mouse::Event::ButtonReleased(mouse::Button::Left), cursor)
        }
    }

    /// What Windows and iced send during real drags: moves past the canvas, a release outside it,
    /// the cursor levitating over the app's header, leaving the window and coming back, the window
    /// losing focus, and a release that never came.
    #[test]
    fn drags_follow_the_real_event_sequence() {
        use mouse::Cursor::{Available, Levitating, Unavailable};
        use FormationSpot::{AMC, DR, GK, STCL, WBR};
        let drag = |from, to| Some(EditorEvent::Drag(Some((from, to))));

        // Past the pitch nothing is under the pointer; a release outside the canvas puts the position back.
        let mut r = Rig::new();
        assert_eq!(r.press(r.at(AMC)), None);
        let p = r.at(STCL);
        assert_eq!(r.move_to(Available(Point::new(p.x + 2.0, p.y + 1.0))), drag(AMC, Some(STCL)));
        let outside = Point::new(r.bounds.x + r.bounds.width + 200.0, r.bounds.y + 40.0);
        assert_eq!(r.move_to(Available(outside)), drag(AMC, None));
        assert_eq!(r.move_to(Available(Point::new(outside.x + 30.0, outside.y))), None);
        assert_eq!(r.release(Available(outside)), Some(EditorEvent::Drag(None)));
        assert!(r.state.drag.is_none());
        assert_eq!(r.release(Available(outside)), None);

        // Over the header the page's scrollable passes a levitating cursor: the drag still follows,
        // and the release lands wherever the cursor is reported.
        let mut r = Rig::new();
        r.press(r.at(AMC));
        assert_eq!(r.move_to(Levitating(r.at(STCL))), drag(AMC, Some(STCL)));
        assert_eq!(r.release(Unavailable), Some(EditorEvent::Move(AMC, STCL)));

        // Out of the window and back: nothing is under it outside, the drop lands where it comes back.
        let mut r = Rig::new();
        r.press(r.at(DR));
        assert_eq!(r.move_to(Available(r.at(WBR))), drag(DR, Some(WBR)));
        assert_eq!(r.mouse(mouse::Event::CursorLeft, Unavailable), drag(DR, None));
        assert_eq!(r.move_to(Available(Point::new(-40.0, -20.0))), None);
        assert_eq!(r.move_to(Available(r.at(WBR))), drag(DR, Some(WBR)));
        assert_eq!(r.release(Available(r.at(WBR))), Some(EditorEvent::Move(DR, WBR)));

        // The window loses focus mid-drag (the release goes elsewhere): the drag is dropped.
        let mut r = Rig::new();
        r.press(r.at(AMC));
        r.move_to(Available(r.at(STCL)));
        assert_eq!(r.send(canvas::Event::Window(iced::window::Event::Unfocused), Unavailable), Some(EditorEvent::Drag(None)));
        assert_eq!(r.release(Available(r.at(STCL))), None);
        assert_eq!(r.move_to(Available(r.at(AMC))), None);

        // A release that never came: the next press drops the old drag, also on the keeper or off the
        // pitch, and starts a new one on a position.
        let mut r = Rig::new();
        r.press(r.at(AMC));
        r.move_to(Available(r.at(STCL)));
        assert_eq!(r.press(r.at(GK)), Some(EditorEvent::Drag(None)));
        assert!(r.state.drag.is_none());
        r.press(r.at(AMC));
        r.move_to(Available(r.at(STCL)));
        assert_eq!(r.press(r.at(DR)), Some(EditorEvent::Drag(None)));
        assert_eq!(r.release(Available(r.at(DR))), Some(EditorEvent::Click(DR)));
        r.press(r.at(AMC));
        r.move_to(Available(r.at(STCL)));
        assert_eq!(r.press(Point::new(0.0, 0.0)), Some(EditorEvent::Drag(None)));

        // A press that has not moved yet is not a drag: leaving the window keeps it a click.
        let mut r = Rig::new();
        r.press(r.at(DR));
        assert_eq!(r.mouse(mouse::Event::CursorLeft, Unavailable), None);
        assert_eq!(r.release(Available(r.at(DR))), Some(EditorEvent::Click(DR)));
    }
}
