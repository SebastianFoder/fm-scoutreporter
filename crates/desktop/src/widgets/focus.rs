//! Keyboard focus for buttons and other controls iced cannot focus (only its text inputs can).
//!
//! `focusable(button, Message::Save)` joins the Tab order (`operation::focus_next` and
//! `focus_previous`, which the app sends for Tab and Shift+Tab), draws a focus ring while focused
//! and sends the message on Enter or Space, as a focused button does on the website. A mouse press
//! anywhere takes the focus away again (the ring is for the keyboard, as `:focus-visible`).
//!
//! ```ignore
//! widgets::focusable(btn::primary(label, Size::Md).on_press(Message::Save), Message::Save)
//! ```
//!
//! Limits: a focused control below the fold is not scrolled into view, and pick lists and
//! checkboxes are not focusable.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Id, Operation, Tree, Widget, operation, tree};
use iced::advanced::{Clipboard, Shell, overlay, renderer};
use iced::keyboard::{self, key::Named};
use iced::{Background, Border, Color, Element, Event, Length, Rectangle, Size, Theme, Vector, mouse};

use crate::theme;

pub struct Focusable<'a, M, Renderer = iced::Renderer> {
    content: Element<'a, M, Theme, Renderer>,
    on_activate: Option<M>,
    id: Option<Id>,
    radius: f32,
}

/// `content` in the Tab order; Enter or Space sends `on_activate`.
pub fn focusable<'a, M, Renderer>(content: impl Into<Element<'a, M, Theme, Renderer>>, on_activate: M) -> Focusable<'a, M, Renderer> {
    Focusable { content: content.into(), on_activate: Some(on_activate), id: None, radius: theme::RADIUS }
}

impl<'a, M, Renderer> Focusable<'a, M, Renderer> {
    /// An id, to focus it from code (`operation::focus(id)`).
    pub fn id(mut self, id: impl Into<Id>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// The ring's corner radius (the control's own).
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }
}

#[derive(Default)]
struct State {
    focused: bool,
}

impl operation::Focusable for State {
    fn is_focused(&self) -> bool {
        self.focused
    }

    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl<M: Clone, Renderer: renderer::Renderer> Widget<M, Theme, Renderer> for Focusable<'_, M, Renderer> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        let state = tree.state.downcast_mut::<State>();
        operation.focusable(self.id.as_ref(), layout.bounds(), state);
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
    }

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
        let state = tree.state.downcast_mut::<State>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(_)) if state.focused => {
                state.focused = false;
                shell.request_redraw();
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) if state.focused && !modifiers.command() && !modifiers.alt() => match key.as_ref() {
                keyboard::Key::Named(Named::Enter | Named::Space) => {
                    if let Some(m) = self.on_activate.clone() {
                        shell.publish(m);
                    }
                    shell.capture_event();
                    return;
                }
                keyboard::Key::Named(Named::Escape) => {
                    state.focused = false;
                    shell.request_redraw();
                }
                _ => {}
            },
            _ => {}
        }
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
        if tree.state.downcast_ref::<State>().focused {
            ring(renderer, theme, layout.bounds(), self.radius);
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

/// The focus ring: 2px in `series-1`, inside the bounds (an outline outside could be clipped).
pub fn ring<Renderer: renderer::Renderer>(renderer: &mut Renderer, theme: &Theme, bounds: Rectangle, radius: f32) {
    let c = theme::colors(theme);
    renderer.fill_quad(
        renderer::Quad { bounds, border: Border { color: c.series1, width: 2.0, radius: radius.into() }, ..Default::default() },
        Background::Color(Color::TRANSPARENT),
    );
}

impl<'a, M: Clone + 'a, Renderer: renderer::Renderer + 'a> From<Focusable<'a, M, Renderer>> for Element<'a, M, Theme, Renderer> {
    fn from(f: Focusable<'a, M, Renderer>) -> Self {
        Element::new(f)
    }
}
