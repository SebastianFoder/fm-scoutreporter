//! Squad analysis (Phase 3, workstream 2): overview, depth chart, rest of the squad, upgrades,
//! trial. Spec: packages/ui/features/squad (React) and crates/ui/src/features/squad on
//! `rust-rewrite`. The squad is `ctx.data.squad` (your club's players, potentials projected);
//! the analysis is `core::squad::analysis::analyse_squad`.

use iced::{Element, Task};

use crate::ctx::Ctx;
use crate::screens::{Action, placeholder};

#[derive(Debug, Default)]
pub struct State {}

#[derive(Clone, Debug)]
pub enum Message {}

impl State {
    pub fn update(&mut self, msg: Message, _ctx: &mut Ctx) -> Action<Message> {
        match msg {}
    }

    pub fn datasets_changed(&mut self, _ctx: &Ctx) -> Task<Message> {
        Task::none()
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let has = ctx.data.squad.as_ref().is_some_and(|s| !s.is_empty());
        placeholder::view(ctx, "squad.title", "squad.intro", "squad.noImport.desktop", has, None)
    }
}
