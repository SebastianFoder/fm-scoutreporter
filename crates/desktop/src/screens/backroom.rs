//! Best backroom (Phase 3, workstream 3): presets, counts, locks and exclusions. Spec:
//! packages/ui/features/staff (BestBackroom) and crates/ui/src/features/staff on `rust-rewrite`.
//! The pick is `core::staff::backroom::pick_backroom`; settings persist under
//! `store::keys::BEST_BACKROOM_SETTINGS`.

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
        placeholder::view(ctx, "staff.backroom.title", "staff.backroom.intro", "staff.noImport.desktop", !ctx.data.staff.is_empty(), None)
    }
}
