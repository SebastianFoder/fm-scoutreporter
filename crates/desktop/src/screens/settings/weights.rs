//! Settings > Weights (Phase 3, Players workstream). Spec: packages/ui/components/WeightConfig.tsx
//! and crates/ui/src/components on `rust-rewrite`. Persist with `ctx.store` under
//! `store::keys::WEIGHT_PROFILES` (`core::settings::load_weight_config` reads and normalises it).

use iced::Element;

use crate::ctx::Ctx;
use crate::screens::Action;
use crate::widgets::{panel, para_muted};

#[derive(Debug, Default)]
pub struct State {}

#[derive(Clone, Debug)]
pub enum Message {}

impl State {
    pub fn update(&mut self, msg: Message, _ctx: &mut Ctx) -> Action<Message> {
        match msg {}
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        panel(para_muted(ctx.tr.t("settings.weights.intro"), ctx.dir)).padding([16, 20]).into()
    }
}
