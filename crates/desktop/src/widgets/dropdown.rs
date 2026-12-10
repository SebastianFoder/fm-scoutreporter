//! A button with a panel that opens under it, over the rest of the screen (CriteriaBar.tsx's
//! Dropdown, the header's language menu). The screen keeps whether it is open; a click outside the
//! panel or Escape sends `on_dismiss`.
//!
//! ```ignore
//! dropdown::drop_down(button, menu, self.open, Message::Close).at_end(true).rtl(dir.rtl)
//! ```

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{self, Operation, Tree, Widget};
use iced::advanced::{Clipboard, Shell, overlay, renderer};
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, keyboard, mouse};

pub struct DropDown<'a, M> {
    underlay: Element<'a, M>,
    panel: Element<'a, M>,
    open: bool,
    on_dismiss: M,
    /// Line the panel's end up with the button's end (the reading end).
    at_end: bool,
    rtl: bool,
}

/// `underlay` with `panel` under it while `open`.
pub fn drop_down<'a, M: Clone + 'a>(underlay: impl Into<Element<'a, M>>, panel: impl Into<Element<'a, M>>, open: bool, on_dismiss: M) -> DropDown<'a, M> {
    DropDown { underlay: underlay.into(), panel: panel.into(), open, on_dismiss, at_end: false, rtl: false }
}

impl<M> DropDown<'_, M> {
    pub fn at_end(mut self, at_end: bool) -> Self {
        self.at_end = at_end;
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }
}

impl<'a, M: Clone + 'a> Widget<M, Theme, Renderer> for DropDown<'a, M> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.underlay), Tree::new(&self.panel)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[self.underlay.as_widget(), self.panel.as_widget()]);
    }

    fn size(&self) -> Size<Length> {
        self.underlay.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.underlay.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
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
        self.underlay.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.underlay.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.underlay.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.underlay.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let mut children = tree.children.iter_mut();
        let under = children.next()?;
        if !self.open {
            return self.underlay.as_widget_mut().overlay(under, layout, renderer, viewport, translation);
        }
        let panel_tree = children.next()?;
        Some(overlay::Element::new(Box::new(Panel {
            panel: &mut self.panel,
            tree: panel_tree,
            anchor: layout.bounds() + translation,
            at_end: self.at_end != self.rtl,
            on_dismiss: self.on_dismiss.clone(),
        })))
    }
}

impl<'a, M: Clone + 'a> From<DropDown<'a, M>> for Element<'a, M> {
    fn from(d: DropDown<'a, M>) -> Self {
        Element::new(d)
    }
}

struct Panel<'a, 'b, M> {
    panel: &'a mut Element<'b, M>,
    tree: &'a mut Tree,
    anchor: Rectangle,
    /// Right-aligned with the button.
    at_end: bool,
    on_dismiss: M,
}

const GAP: f32 = 4.0;

impl<M: Clone> overlay::Overlay<M, Theme, Renderer> for Panel<'_, '_, M> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        let node = self.panel.as_widget_mut().layout(self.tree, renderer, &layout::Limits::new(Size::ZERO, bounds));
        let size = node.size();
        let mut x = if self.at_end { self.anchor.x + self.anchor.width - size.width } else { self.anchor.x };
        x = x.min(bounds.width - size.width).max(0.0);
        let mut y = self.anchor.y + self.anchor.height + GAP;
        if y + size.height > bounds.height {
            // No room below: above the button.
            y = (self.anchor.y - GAP - size.height).max(0.0);
        }
        node.move_to(Point::new(x, y))
    }

    fn draw(&self, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor) {
        self.panel.as_widget().draw(self.tree, renderer, theme, style, layout, cursor, &layout.bounds());
    }

    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn widget::Operation) {
        self.panel.as_widget_mut().operate(self.tree, layout, renderer, operation);
    }

    fn update(&mut self, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>) {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(_)) if !cursor.is_over(layout.bounds()) && !cursor.is_over(self.anchor) => {
                shell.publish(self.on_dismiss.clone());
                return;
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key: keyboard::Key::Named(keyboard::key::Named::Escape), .. }) => {
                shell.publish(self.on_dismiss.clone());
                shell.capture_event();
                return;
            }
            _ => {}
        }
        self.panel.as_widget_mut().update(self.tree, event, layout, cursor, renderer, clipboard, shell, &layout.bounds());
        if matches!(event, Event::Mouse(_)) && cursor.is_over(layout.bounds()) {
            shell.capture_event();
        }
    }

    fn mouse_interaction(&self, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer) -> mouse::Interaction {
        self.panel.as_widget().mouse_interaction(self.tree, layout, cursor, &layout.bounds(), renderer)
    }

    fn overlay<'c>(&'c mut self, layout: Layout<'c>, renderer: &Renderer) -> Option<overlay::Element<'c, M, Theme, Renderer>> {
        let bounds = layout.bounds();
        self.panel.as_widget_mut().overlay(self.tree, layout, renderer, &bounds, Vector::ZERO)
    }
}
