//! Settings > Look > Attribute colours and highlighted attributes (Phase 3, Players workstream).
//! Spec: packages/ui/components/AttributeColorConfig.tsx and HighlightedAttributesConfig.tsx.
//! Profiles persist under `store::keys::ATTRIBUTE_COLOR_PROFILES` and `HIGHLIGHT_PROFILES`
//! (`core::settings::ColourConfig` / `HighlightConfig` load them).
//!
//! For now: the active thresholds as a preview row of attribute cells, 1 to 20.

use iced::widget::{column, row};
use iced::{Element, Length};
use scoutreporter_core::settings::ColourConfig;

use crate::ctx::Ctx;
use crate::screens::Action;
use crate::store::keys;
use crate::widgets::{attribute, para_muted};

#[derive(Debug, Default)]
pub struct State {}

#[derive(Clone, Debug)]
pub enum Message {}

impl State {
    pub fn update(&mut self, msg: Message, _ctx: &mut Ctx) -> Action<Message> {
        match msg {}
    }

    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let config = ColourConfig::load(ctx.store.get(keys::ATTRIBUTE_COLOR_PROFILES));
        let t = config.thresholds();
        // The preview is a picture of the scale: left to right in every language.
        let cells = row((1..=20u8).map(|v| attribute::cell(v, &t, false, 26.0, 24.0))).spacing(3);
        column![para_muted(ctx.tr.t("settings.colours.intro"), ctx.dir), cells].spacing(8).width(Length::Fill).into()
    }
}
