//! Text the user can select and copy, as on the website: drag or double-click to select, Ctrl+C to
//! copy, an I-beam cursor on hover. It is a text input drawn as plain text that throws every edit
//! away, so typing, pasting and cutting change nothing.
//!
//! ```ignore
//! widgets::selectable(&player.name, 28.0, fonts::BOLD, dir)
//! ```
//!
//! Limits: one line (a long value scrolls sideways instead of wrapping), and it is not in the Tab
//! order.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{Clipboard, Shell, renderer};
use iced::widget::text_input;
use iced::{Background, Border, Color, Element, Event, Font, Length, Rectangle, Renderer, Size, Theme, mouse};

use crate::rtl::Dir;
use crate::theme;

/// `value` as selectable text in `size` and `font`, aligned to the start of the line.
pub fn selectable<'a, M: 'a>(value: &str, size: f32, font: Font, dir: Dir) -> Element<'a, M> {
    let input = text_input("", value).on_input(|_| ()).size(size).font(font).padding(0).width(Length::Fill).align_x(dir.text_start()).style(style);
    Element::new(Selectable { input: input.into() })
}

fn style(theme: &Theme, _status: text_input::Status) -> text_input::Style {
    let c = theme::colors(theme);
    text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border::default(),
        icon: c.muted,
        placeholder: c.muted,
        value: c.ink,
        selection: theme::alpha(c.series1, 0.35),
    }
}

/// The text input, with its own messages (the edits) dropped.
struct Selectable<'a> {
    input: Element<'a, (), Theme, Renderer>,
}

impl<M> Widget<M, Theme, Renderer> for Selectable<'_> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.input)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.input));
    }

    fn size(&self) -> Size<Length> {
        self.input.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.input.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.input.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    /// Not passed on: focus operations (Tab, "focus the search box") skip the text.
    fn operate(&mut self, _tree: &mut Tree, _layout: Layout<'_>, _renderer: &Renderer, _operation: &mut dyn Operation) {}

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let mut edits = Vec::new();
        let mut inner = Shell::new(&mut edits);
        self.input.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, &mut inner, viewport);
        // Everything but the messages, as Shell::merge does.
        if inner.is_event_captured() {
            shell.capture_event();
        }
        shell.request_redraw_at(inner.redraw_request());
        shell.request_input_method(inner.input_method());
        if inner.is_layout_invalid() {
            shell.invalidate_layout();
        }
        if inner.are_widgets_invalid() {
            shell.invalidate_widgets();
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.input.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.input.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }
}
