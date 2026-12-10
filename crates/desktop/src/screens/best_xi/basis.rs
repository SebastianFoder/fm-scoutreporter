//! Score on current attributes or at full potential (ScoreBasisToggle.tsx); potential needs CA and
//! PA (a scan with hidden attributes).

use iced::widget::{column, text};
use iced::{Element, Length};
use serde::Serialize;

use crate::ctx::Ctx;
use crate::i18n::s;
use crate::theme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ScoreBasis {
    #[default]
    Current,
    Potential,
}

impl ScoreBasis {
    pub fn as_str(self) -> &'static str {
        match self {
            ScoreBasis::Current => "current",
            ScoreBasis::Potential => "potential",
        }
    }
}

/// The label, the two options (potential disabled without CA/PA) and the note when it is.
/// `view_name` is the FM view's name, not translated.
pub fn toggle<'a, M: Clone + 'a>(ctx: &Ctx, value: ScoreBasis, on: impl Fn(ScoreBasis) -> M, potential_available: bool, view_name: &str) -> Element<'a, M> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let options = vec![
        (ScoreBasis::Current, tr.t("fm.attributes.currentAbility"), Some(on(ScoreBasis::Current))),
        (ScoreBasis::Potential, tr.t("bestXi.basis.potential"), potential_available.then(|| on(ScoreBasis::Potential))),
    ];
    let control = super::ui::segmented_fill(options, value, theme::SMALL, dir);
    let mut col = column![text(tr.t("bestXi.basis.label")).size(theme::SMALL).style(theme::muted).width(Length::Fill).align_x(dir.text_start()), control]
        .spacing(4)
        .width(Length::Fill);
    if !potential_available {
        col = col.push(text(tr.f("bestXi.basis.needs", &[("view", s(view_name))])).size(theme::TINY).style(theme::muted).width(Length::Fill).align_x(dir.text_start()));
    }
    col.into()
}
