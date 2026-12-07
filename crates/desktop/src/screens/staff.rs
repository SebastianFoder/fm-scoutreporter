//! Staff (Phase 3, workstream 3): the staff list with role scores, filters and detail. Spec:
//! packages/ui/features/staff (React) and crates/ui/src/features/staff on `rust-rewrite`. Every
//! member is already scored on every role (`ctx.data.staff.scores`, same order as `.staff`); use
//! `widgets::table` for the list.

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
        placeholder::view(ctx, "staff.list.title", "staff.list.intro", "staff.noImport.desktop", !ctx.data.staff.is_empty(), None)
    }
}
