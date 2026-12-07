//! Best XI (Phase 3, workstream 2): formations, the formation editor, roles per slot, budget,
//! current or full-potential basis. Spec: packages/ui/features/best-xi (React) and the Leptos port
//! on `rust-rewrite` (crates/ui/src/features/best_xi). The solver is `core::best_xi::solver`; run it
//! with `work::blocking` (it can take a while on 40,000 players).
//!
//! For now: the frame, and an empty 4-4-2 on the pitch widget.

use iced::widget::container;
use iced::{Element, Length, Task};
use scoutreporter_core::position_slots::PositionSlot;

use crate::ctx::Ctx;
use crate::screens::{Action, placeholder};
use crate::theme;
use crate::widgets::pitch::{Marker, Pitch};

#[derive(Debug, Default)]
pub struct State {
    /// The marker picked on the pitch.
    selected: Option<usize>,
}

#[derive(Clone, Debug)]
pub enum Message {
    Marker(usize),
}

const SLOTS: [PositionSlot; 11] = [
    PositionSlot::GK,
    PositionSlot::DL,
    PositionSlot::DC,
    PositionSlot::DC,
    PositionSlot::DR,
    PositionSlot::ML,
    PositionSlot::MC,
    PositionSlot::MC,
    PositionSlot::MR,
    PositionSlot::ST,
    PositionSlot::ST,
];

impl State {
    pub fn update(&mut self, msg: Message, _ctx: &mut Ctx) -> Action<Message> {
        match msg {
            Message::Marker(i) => {
                self.selected = Some(i);
                Action::none()
            }
        }
    }

    /// New datasets were loaded.
    pub fn datasets_changed(&mut self, _ctx: &Ctx) -> Task<Message> {
        self.selected = None;
        Task::none()
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let c = ctx.colors();
        // Two players in the same slot stand side by side.
        let markers = SLOTS
            .iter()
            .enumerate()
            .map(|(i, slot)| {
                let (mut x, y) = slot.xy();
                let twins: Vec<usize> = SLOTS.iter().enumerate().filter(|(_, s)| *s == slot).map(|(j, _)| j).collect();
                if twins.len() == 2 {
                    x += if twins[0] == i { -9.0 } else { 9.0 };
                }
                Marker {
                    x: x as f32,
                    y: y as f32,
                    label: slot.as_str().to_string(),
                    caption: String::new(),
                    radius: 5.0,
                    fill: c.surface,
                    ink: c.ink,
                    selected: self.selected == Some(i),
                }
            })
            .collect();
        let pitch = Pitch::new(markers).on_marker(Message::Marker).view(Length::Fixed(340.0), Length::Fixed(500.0));
        let body = container(pitch).padding(12).style(theme::panel).into();
        placeholder::view(ctx, "fm.terms.bestXi", "bestXi.intro", "bestXi.noImport.desktop", !ctx.data.players.is_empty(), Some(body))
    }
}
