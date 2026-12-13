//! PositionMap.tsx: a small pitch with the slots a player can play lit up, and the position string
//! under it. Left to right in every language.

use iced::mouse;
use iced::widget::canvas::{self, Cache, Geometry, Path, Stroke};
use iced::widget::{column, text};
use iced::{Alignment, Color, Element, Point, Rectangle, Renderer, Theme};
use scoutreporter_core::position_slots::{PositionSlot, parse_position_slots};

use crate::theme::{self, alpha, colors};
use crate::widgets::pitch::{draw_pitch, fit};

struct Map {
    on: Vec<PositionSlot>,
    cache: Cache,
}

impl<M> canvas::Program<M> for Map {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let chrome = colors(theme).chrome;
        vec![self.cache.draw(renderer, bounds.size(), |frame| {
            let (scale, o) = fit(bounds.size());
            draw_pitch(frame, scale, o, alpha(Color::WHITE, 0.55));
            for slot in PositionSlot::ALL {
                let (x, y) = slot.xy();
                let centre = Point::new(o.x + x as f32 * scale, o.y + y as f32 * scale);
                if self.on.contains(&slot) {
                    let disc = Path::circle(centre, 4.4 * scale);
                    frame.fill(&disc, Color::WHITE);
                    frame.stroke(&disc, Stroke::default().with_color(chrome).with_width(1.2 * scale));
                } else {
                    frame.fill(&Path::circle(centre, 2.0 * scale), alpha(Color::WHITE, 0.28));
                }
            }
        })]
    }
}

/// The map for an FM position string ("AM (R), ST (C)"), `width` px wide (height follows).
pub fn view<'a, M: 'a>(position: &str, width: f32) -> Element<'a, M> {
    let map = Map { on: parse_position_slots(position), cache: Cache::new() };
    let height = width * 150.0 / 102.0;
    column![
        canvas::Canvas::new(map).width(width).height(height),
        text(position.to_string()).size(theme::TINY).style(theme::muted),
    ]
    .spacing(4)
    .align_x(Alignment::Center)
    .into()
}
