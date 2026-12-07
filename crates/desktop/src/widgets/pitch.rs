//! A football pitch drawn on a canvas (68 x 100 units, attacking upwards, as the website's SVGs and
//! `core::position_slots::PositionSlot::xy`), with markers on it. Always left to right, also in
//! Arabic: a pitch is a picture, not text.
//!
//! The Best XI and the formation editor (Phase 3) draw their line-up with [`Pitch`]: one
//! [`Marker`] per slot, a click on a marker sends `on_marker(index)`, a click elsewhere
//! `on_empty(x, y)` in pitch units (for dragging a slot to a new place).

use iced::mouse;
use iced::widget::canvas::{self, Cache, Frame, Geometry, Path, Stroke, Text};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::fonts;
use crate::theme::{alpha, colors, oklch};

/// Pitch size in units.
pub const W: f32 = 68.0;
pub const H: f32 = 100.0;

/// The grass (the website's fixed `oklch(0.5 0.12 150)`, the same in both themes).
pub fn grass() -> Color {
    oklch(0.5, 0.12, 150.0)
}

/// One marker: a disc at (x, y) in pitch units, with a short label inside and a caption below.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub x: f32,
    pub y: f32,
    /// Inside the disc (a number, a grade); may be empty.
    pub label: String,
    /// Under the disc (a name, a role); may be empty.
    pub caption: String,
    /// Disc radius in units.
    pub radius: f32,
    pub fill: Color,
    pub ink: Color,
    pub selected: bool,
}

/// Map pitch units to the widget's bounds, keeping the pitch's proportions, centred.
pub fn fit(bounds: Size) -> (f32, Point) {
    let scale = (bounds.width / W).min(bounds.height / H);
    let offset = Point::new((bounds.width - W * scale) / 2.0, (bounds.height - H * scale) / 2.0);
    (scale, offset)
}

/// Draw the grass and the lines into `frame` (shared with the position map).
pub fn draw_pitch(frame: &mut Frame, scale: f32, o: Point, line: Color) {
    let p = |x: f32, y: f32| Point::new(o.x + x * scale, o.y + y * scale);
    let rect = |x: f32, y: f32, w: f32, h: f32| Path::rectangle(p(x, y), Size::new(w * scale, h * scale));
    frame.fill(&Path::rounded_rectangle(p(0.5, 0.5), Size::new(67.0 * scale, 99.0 * scale), (2.0 * scale).into()), grass());
    let stroke = Stroke::default().with_color(line).with_width((0.7 * scale).max(1.0));
    frame.stroke(&rect(2.5, 2.5, 63.0, 95.0), stroke);
    frame.stroke(&Path::line(p(2.5, 50.0), p(65.5, 50.0)), stroke);
    frame.stroke(&Path::circle(p(34.0, 50.0), 8.0 * scale), stroke);
    frame.stroke(&rect(16.0, 2.5, 36.0, 14.0), stroke);
    frame.stroke(&rect(16.0, 83.5, 36.0, 14.0), stroke);
}

pub struct Pitch<M> {
    pub markers: Vec<Marker>,
    pub on_marker: Option<Box<dyn Fn(usize) -> M>>,
    pub on_empty: Option<Box<dyn Fn(f32, f32) -> M>>,
    cache: Cache,
}

impl<M> Pitch<M> {
    pub fn new(markers: Vec<Marker>) -> Self {
        Pitch { markers, on_marker: None, on_empty: None, cache: Cache::new() }
    }

    pub fn on_marker(mut self, f: impl Fn(usize) -> M + 'static) -> Self {
        self.on_marker = Some(Box::new(f));
        self
    }

    pub fn on_empty(mut self, f: impl Fn(f32, f32) -> M + 'static) -> Self {
        self.on_empty = Some(Box::new(f));
        self
    }

    pub fn view<'a>(self, width: impl Into<Length>, height: impl Into<Length>) -> Element<'a, M>
    where
        M: 'a,
    {
        canvas::Canvas::new(self).width(width).height(height).into()
    }

    fn hit(&self, bounds: Rectangle, at: Point) -> Option<usize> {
        let (scale, o) = fit(bounds.size());
        self.markers.iter().position(|m| {
            let c = Point::new(o.x + m.x * scale, o.y + m.y * scale);
            c.distance(at) <= (m.radius * scale).max(8.0)
        })
    }
}

impl<M> canvas::Program<M> for Pitch<M> {
    type State = ();

    fn update(&self, _state: &mut (), event: &canvas::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<M>> {
        let canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event else { return None };
        let at = cursor.position_in(bounds)?;
        match self.hit(bounds, at) {
            Some(i) => self.on_marker.as_ref().map(|f| canvas::Action::publish(f(i)).and_capture()),
            None => {
                let (scale, o) = fit(bounds.size());
                let (x, y) = ((at.x - o.x) / scale, (at.y - o.y) / scale);
                if !(0.0..=W).contains(&x) || !(0.0..=H).contains(&y) {
                    return None;
                }
                self.on_empty.as_ref().map(|f| canvas::Action::publish(f(x, y)).and_capture())
            }
        }
    }

    fn draw(&self, _state: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _cursor: mouse::Cursor) -> Vec<Geometry> {
        let c = colors(theme);
        let geometry = self.cache.draw(renderer, bounds.size(), |frame| {
            let (scale, o) = fit(bounds.size());
            draw_pitch(frame, scale, o, alpha(Color::WHITE, 0.55));
            for m in &self.markers {
                let centre = Point::new(o.x + m.x * scale, o.y + m.y * scale);
                let r = m.radius * scale;
                frame.fill(&Path::circle(centre, r), m.fill);
                let ring = if m.selected { c.series1 } else { alpha(Color::BLACK, 0.25) };
                frame.stroke(&Path::circle(centre, r), Stroke::default().with_color(ring).with_width(if m.selected { 3.0 } else { 1.0 }));
                if !m.label.is_empty() {
                    frame.fill_text(Text {
                        content: m.label.clone(),
                        position: centre,
                        color: m.ink,
                        size: (r * 1.0).max(10.0).into(),
                        font: fonts::CONDENSED_HEAVY,
                        align_x: iced::widget::text::Alignment::Center,
                        align_y: iced::alignment::Vertical::Center,
                        ..Text::default()
                    });
                }
                if !m.caption.is_empty() {
                    frame.fill_text(Text {
                        content: m.caption.clone(),
                        position: Point::new(centre.x, centre.y + r + 3.0),
                        color: Color::WHITE,
                        size: 12.0.into(),
                        font: fonts::SEMIBOLD,
                        align_x: iced::widget::text::Alignment::Center,
                        align_y: iced::alignment::Vertical::Top,
                        ..Text::default()
                    });
                }
            }
        });
        vec![geometry]
    }

    fn mouse_interaction(&self, _state: &(), bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        match cursor.position_in(bounds) {
            Some(at) if self.on_marker.is_some() && self.hit(bounds, at).is_some() => mouse::Interaction::Pointer,
            _ => mouse::Interaction::default(),
        }
    }
}
