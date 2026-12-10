//! What the Weights, Columns and attribute colour tabs share: the profile select, its name, and
//! Create New / Duplicate / Delete; and the group headings.

use iced::widget::{column, container, pick_list, text, text_input};
use iced::{Alignment, Element, Length, Theme};

use crate::ctx::Ctx;
use crate::theme::{self, colors};
use crate::widgets::button::{self as btn, Kind, Size};
use crate::widgets;

/// A profile in the select.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub id: String,
    label: String,
}

impl Choice {
    pub fn new(id: &str, label: String) -> Choice {
        Choice { id: id.to_string(), label }
    }
}

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// `profile-<Date.now()>`, as the web app names new profiles.
pub fn new_id() -> String {
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    format!("profile-{ms}")
}

/// Profile select, name, and the buttons. `on_new` None: no "Create New" (attribute colours).
#[allow(clippy::too_many_arguments)]
pub fn header<'a, M: Clone + 'a>(
    ctx: &Ctx,
    choices: Vec<Choice>,
    active_id: &str,
    name: &str,
    on_select: impl Fn(Choice) -> M + 'a,
    on_name: impl Fn(String) -> M + 'a,
    on_new: Option<M>,
    on_duplicate: M,
    on_delete: M,
) -> Element<'a, M> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let can_delete = choices.len() > 1;
    let selected = choices.iter().find(|c| c.id == active_id).cloned();
    let label = |s: String| -> Element<'a, M> { widgets::small(s).width(Length::Fill).align_x(dir.text_start()).into() };
    let select = pick_list(choices, selected, on_select).width(Length::Fill).text_size(theme::SM).padding([7, 10]).style(theme::select).menu_style(theme::menu);
    let input = text_input(&tr.t("settings.profiles.namePlaceholder"), name).on_input(on_name).size(theme::SM).padding([7, 10]).style(theme::field);
    let input = if dir.rtl { input.align_x(iced::alignment::Horizontal::Right) } else { input };
    let mut buttons: Vec<Element<'a, M>> = Vec::new();
    if let Some(m) = on_new {
        buttons.push(btn::outline(tr.t("settings.profiles.createNew"), Size::Sm).on_press(m).into());
    }
    buttons.push(btn::outline(tr.t("common.duplicate"), Size::Sm).on_press(on_duplicate).into());
    buttons.push(btn::button(tr.t("common.delete"), Kind::Red, Size::Sm).on_press_maybe(can_delete.then_some(on_delete)).into());
    column![
        column![label(tr.t("settings.profiles.profile")), select].spacing(4),
        column![label(tr.t("settings.profiles.name")), input].spacing(4),
        container(btn::group(buttons, dir)).width(Length::Fill).align_x(dir.start()),
    ]
    .spacing(8)
    .into()
}

/// A group heading: the title at the start, a count at the end, on the page colour between rules.
pub fn group_title<'a, M: 'a>(ctx: &Ctx, title: String, count: String) -> Element<'a, M> {
    let dir = ctx.dir;
    let r = dir
        .row([widgets::section_title(title).width(Length::Fill).align_x(dir.text_start()).into(), text(count).size(theme::TINY).style(theme::muted).into()])
        .align_y(Alignment::Center);
    column![
        widgets::hr(),
        container(r).padding([6, 4]).width(Length::Fill).style(|t: &Theme| container::Style { background: Some(colors(t).paper.into()), ..Default::default() }),
        widgets::hr()
    ]
    .into()
}
