//! A modal (Modal.tsx) and a side panel (PlayerPanel.tsx) over the screen.
//!
//! Both wrap the screen: `overlay::modal(screen, dialog, Message::Close)`. A click on the dimmed
//! backdrop sends the close message; Escape should too (route `Key::Escape` from the screen's
//! `key` handler). The side panel docks at the reading end (right, or left for right to left).

use iced::widget::{center, container, mouse_area, opaque, stack};
use iced::{Element, Length};

use crate::rtl::Dir;
use crate::theme;

/// `base` with a centred dialog over a dimmed backdrop.
pub fn modal<'a, M: Clone + 'a>(base: impl Into<Element<'a, M>>, dialog: impl Into<Element<'a, M>>, on_close: M, max_width: f32) -> Element<'a, M> {
    let dialog = container(dialog).max_width(max_width).padding(20).style(theme::floating);
    stack![
        base.into(),
        opaque(mouse_area(center(opaque(dialog)).style(theme::backdrop)).on_press(on_close))
    ]
    .into()
}

/// `base` with a panel docked at the reading end, `width` wide, over a light backdrop.
pub fn side_panel<'a, M: Clone + 'a>(base: impl Into<Element<'a, M>>, panel: impl Into<Element<'a, M>>, on_close: M, width: f32, dir: Dir) -> Element<'a, M> {
    let panel = container(panel).width(width).height(Length::Fill).style(theme::side_panel);
    let backdrop: Element<'a, M> = mouse_area(container(iced::widget::space()).width(Length::Fill).height(Length::Fill)).on_press(on_close).into();
    let row = dir.row([backdrop, opaque(panel)]).height(Length::Fill);
    stack![base.into(), row].into()
}
