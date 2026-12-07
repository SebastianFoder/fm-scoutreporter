//! Compare players side by side (Phase 3). Spec: packages/ui/features/players/compare and
//! crates/ui/src/features/players on `rust-rewrite`.

use iced::Element;

use crate::ctx::Ctx;
use crate::screens::{Action, placeholder};

#[derive(Debug, Default)]
pub struct State {
    /// Unique IDs of the players compared.
    pub ids: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum Message {}

impl State {
    pub fn update(&mut self, msg: Message, _ctx: &mut Ctx) -> Action<Message> {
        match msg {}
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        placeholder::view(ctx, "players.compare.title", "players.compare.intro", "players.home.emptyDesktop", !ctx.data.players.is_empty(), None)
    }
}
