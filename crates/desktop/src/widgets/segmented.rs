//! SegmentedControl.tsx: a row of two to four mutually exclusive buttons, the app's toggle for
//! small either/or choices.
//!
//! ```ignore
//! segmented::view(&[(ThemeChoice::Light, tr.t("settings.theme.light")), ...], current, Message::Theme, Size::Md, dir)
//! ```

use iced::widget::{button, container, text};
use iced::{Border, Element, Length, Theme};

use crate::fonts;
use crate::rtl::Dir;
use crate::theme::{self, colors};
use crate::widgets::button::Size;

/// The options as (value, label); `on_select` gets the picked value.
pub fn view<'a, T, M>(options: &[(T, String)], selected: T, on_select: impl Fn(T) -> M + 'a, size: Size, dir: Dir) -> Element<'a, M>
where
    T: Copy + PartialEq + 'a,
    M: Clone + 'a,
{
    let (h, ts) = match size {
        Size::Sm => (32.0, theme::SMALL),
        _ => (36.0, theme::SM),
    };
    let items: Vec<Element<'a, M>> = options
        .iter()
        .map(|(value, label)| {
            let active = *value == selected;
            let t = text(label.clone()).size(ts).font(if active { fonts::SEMIBOLD } else { fonts::REGULAR });
            button(container(t).center_y(Length::Fill))
                .height(h)
                .padding([0, 12])
                .style(theme::segment(active))
                .on_press(on_select(*value))
                .into()
        })
        .collect();
    container(dir.row(items))
        .style(|t: &Theme| container::Style {
            border: Border { color: colors(t).line, width: 1.0, radius: theme::RADIUS.into() },
            ..Default::default()
        })
        .padding(1)
        .clip(true)
        .into()
}
