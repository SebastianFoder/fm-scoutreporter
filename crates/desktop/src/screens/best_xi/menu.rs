//! A select with group headings (`<select>` with `<optgroup>`), which iced's pick_list cannot show:
//! a field that opens a list over the page, with headings that cannot be picked. The screen keeps
//! whether it is open and which row is highlighted, so the keyboard can drive it (arrows, Home,
//! End, Enter, Escape) through the screen's `key`.

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::{self, Tree, Widget};
use iced::advanced::{Clipboard, Shell};
use iced::keyboard::key::Named;
use iced::widget::{Id, button, column, container, mouse_area, scrollable, text};
use iced::{Border, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, mouse};

use crate::rtl::Dir;
use crate::{fonts, theme, widgets};

/// The list's scrollable, to keep the highlighted row in view.
pub const LIST_ID: &str = "grouped-select-list";
/// Row heights, fixed so a row's offset in the list is known.
pub const ITEM_H: f32 = 30.0;
pub const HEADING_H: f32 = 28.0;
/// The list is at most this tall.
pub const MAX_H: f32 = 320.0;

/// A row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row<T> {
    Heading(String),
    Item(T, String),
}

/// The items of `rows`, in order.
pub fn items<T>(rows: &[Row<T>]) -> impl Iterator<Item = (&T, &str)> {
    rows.iter().filter_map(|r| match r {
        Row::Item(v, l) => Some((v, l.as_str())),
        Row::Heading(_) => None,
    })
}

/// The scroll offset that puts item `index` in the middle of the list.
pub fn offset_of<T>(rows: &[Row<T>], index: usize) -> f32 {
    let mut y = 0.0;
    let mut n = 0;
    for r in rows {
        match r {
            Row::Heading(_) => y += HEADING_H,
            Row::Item(..) => {
                if n == index {
                    return (y - (MAX_H - ITEM_H) / 2.0).max(0.0);
                }
                n += 1;
                y += ITEM_H;
            }
        }
    }
    0.0
}

/// What a key does to the open list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Highlight this item.
    To(usize),
    /// Pick the highlighted item.
    Pick,
    Close,
    /// Not the list's key; the list keeps it from the rest of the screen.
    Ignore,
}

/// A key on the open list of `count` items, with item `at` highlighted.
pub fn key(named: Named, at: usize, count: usize) -> Key {
    let last = count.saturating_sub(1);
    match named {
        Named::ArrowUp => Key::To(at.saturating_sub(1)),
        Named::ArrowDown => Key::To((at + 1).min(last)),
        Named::PageUp => Key::To(at.saturating_sub(8)),
        Named::PageDown => Key::To((at + 8).min(last)),
        Named::Home => Key::To(0),
        Named::End => Key::To(last),
        Named::Enter | Named::Space => Key::Pick,
        Named::Escape | Named::Tab => Key::Close,
        _ => Key::Ignore,
    }
}

/// What the select sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuEvent {
    /// The field was clicked: open or close the list.
    Toggle,
    /// A press outside the list.
    Dismiss,
    /// The pointer is on item n.
    Hover(usize),
    /// Item n was clicked.
    Pick(usize),
}

/// The field and, while `open` is Some, its list with that item highlighted (an index among the
/// items, headings not counted); `current` is the label shown in the field.
pub fn view<'a, T, M: Clone + 'a>(rows: &[Row<T>], current: String, open: Option<usize>, on: impl Fn(MenuEvent) -> M, dir: Dir) -> Element<'a, M> {
    let highlight = open;
    let open = open.is_some();
    let arrow = text(<Renderer as iced::advanced::text::Renderer>::ARROW_DOWN_ICON.to_string())
        .font(<Renderer as iced::advanced::text::Renderer>::ICON_FONT)
        .size(theme::SM)
        .style(theme::muted);
    let label = text(current).size(theme::SM).wrapping(text::Wrapping::None).width(Length::Fill).align_x(dir.text_start());
    let field = button(dir.row([label.into(), arrow.into()]).spacing(8).align_y(iced::Alignment::Center))
        .padding([7, 10])
        .width(Length::Fill)
        .on_press(on(MenuEvent::Toggle))
        .style(move |t: &Theme, status| {
            let c = theme::colors(t);
            let line = if open {
                c.series1
            } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                theme::alpha(c.muted, 0.6)
            } else {
                c.line
            };
            button::Style { background: Some(c.surface.into()), text_color: c.ink, border: Border { color: line, width: 1.0, radius: theme::RADIUS.into() }, ..Default::default() }
        });
    // Tab reaches the field; Enter or Space opens the list, and picks the highlighted item while open.
    let field = widgets::focusable(field, highlight.map_or_else(|| on(MenuEvent::Toggle), |i| on(MenuEvent::Pick(i))));
    let dismiss = on(MenuEvent::Dismiss);
    if !open {
        return Grouped { field: field.into(), menu: iced::widget::space().into(), open, dismiss }.into();
    }
    let mut list = column![].width(Length::Fill);
    let mut n = 0;
    for r in rows {
        match r {
            Row::Heading(h) => {
                let t = text(h.clone()).size(theme::SMALL).font(fonts::SEMIBOLD).style(theme::muted).width(Length::Fill).align_x(dir.text_start());
                list = list.push(container(t).height(HEADING_H).padding(dir.pad(0.0, 10.0, 0.0, 10.0)).center_y(HEADING_H));
            }
            Row::Item(_, l) => {
                let i = n;
                n += 1;
                let lit = highlight == Some(i);
                let t = text(l.clone()).size(theme::SM).wrapping(text::Wrapping::None).width(Length::Fill).align_x(dir.text_start());
                let b = button(container(t).center_y(Length::Fill))
                    .height(ITEM_H)
                    .width(Length::Fill)
                    .padding(dir.pad(0.0, 10.0, 0.0, 18.0))
                    .on_press(on(MenuEvent::Pick(i)))
                    .style(move |t: &Theme, _| {
                        let c = theme::colors(t);
                        let (bg, ink) = if lit { (Some(c.accent.into()), c.on_accent) } else { (None, c.ink) };
                        button::Style { background: bg, text_color: ink, ..Default::default() }
                    });
                list = list.push(mouse_area(b).on_enter(on(MenuEvent::Hover(i))));
            }
        }
    }
    let menu = container(scrollable(list).id(Id::new(LIST_ID)).style(theme::scrollbars))
        .padding(1)
        .width(Length::Fill)
        .max_height(MAX_H)
        // No shadow: the software renderer redraws only what changed, and a shadow drawn again
        // over itself darkens the list when the highlight moves.
        .style(|t: &Theme| container::Style { shadow: Default::default(), ..theme::floating(t) });
    Grouped { field: field.into(), menu: menu.into(), open, dismiss }.into()
}

/// The select: the field in the page and, while open, the list in an overlay under it (over it
/// when there is more room above). A press outside the list closes it. One widget whether open or
/// not, so the field keeps its keyboard focus.
struct Grouped<'a, M> {
    field: Element<'a, M>,
    menu: Element<'a, M>,
    open: bool,
    dismiss: M,
}

impl<M: Clone> Widget<M, Theme, Renderer> for Grouped<'_, M> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.field), Tree::new(&self.menu)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.field, &self.menu]);
    }

    fn size(&self) -> Size<Length> {
        self.field.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.field.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        self.field.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
        // The list takes presses on it; any other press but the field's own (which toggles) closes it.
        if self.open
            && let Event::Mouse(mouse::Event::ButtonPressed(_)) = event
            && !cursor.is_over(layout.bounds())
        {
            shell.publish(self.dismiss.clone());
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.field.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.field.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn widget::Operation) {
        self.field.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let (field, menu) = tree.children.split_at_mut(1);
        if !self.open {
            return self.field.as_widget_mut().overlay(&mut field[0], layout, renderer, viewport, translation);
        }
        let bounds = layout.bounds();
        Some(overlay::Element::new(Box::new(List { menu: &mut self.menu, tree: &mut menu[0], at: bounds.position() + translation, field: bounds.size() })))
    }
}

struct List<'a, 'b, M> {
    menu: &'b mut Element<'a, M>,
    tree: &'b mut Tree,
    /// The field's top left corner and size, in window coordinates.
    at: Point,
    field: Size,
}

const GAP: f32 = 4.0;

impl<M> overlay::Overlay<M, Theme, Renderer> for List<'_, '_, M> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        let below = bounds.height - (self.at.y + self.field.height + GAP) - 8.0;
        let above = self.at.y - GAP - 8.0;
        let room = below.max(above).max(ITEM_H * 3.0);
        let limits = layout::Limits::new(Size::ZERO, Size::new(self.field.width, room.min(MAX_H))).width(self.field.width);
        let node = self.menu.as_widget_mut().layout(self.tree, renderer, &limits);
        let h = node.size().height;
        let y = if h <= below || below >= above { self.at.y + self.field.height + GAP } else { self.at.y - GAP - h };
        node.move_to(Point::new(self.at.x, y))
    }

    fn draw(&self, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor) {
        self.menu.as_widget().draw(self.tree, renderer, theme, style, layout, cursor, &layout.bounds());
    }

    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn widget::Operation) {
        self.menu.as_widget_mut().operate(self.tree, layout, renderer, operation);
    }

    fn update(&mut self, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>) {
        let bounds = layout.bounds();
        self.menu.as_widget_mut().update(self.tree, event, layout, cursor, renderer, clipboard, shell, &bounds);
        if cursor.is_over(bounds) && matches!(event, Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::ButtonReleased(_) | mouse::Event::WheelScrolled { .. })) {
            shell.capture_event();
        }
    }

    fn mouse_interaction(&self, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer) -> mouse::Interaction {
        self.menu.as_widget().mouse_interaction(self.tree, layout, cursor, &layout.bounds(), renderer)
    }
}

impl<'a, M: Clone + 'a> From<Grouped<'a, M>> for Element<'a, M> {
    fn from(g: Grouped<'a, M>) -> Self {
        Element::new(g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_skip_headings_and_centre_the_item() {
        let rows = vec![Row::Heading("Yours".into()), Row::Item(1, "A".into()), Row::Heading("Presets".into())];
        let mut rows = rows;
        rows.extend((2..40).map(|i| Row::Item(i, format!("P{i}"))));
        assert_eq!(items(&rows).count(), 39);
        assert_eq!(offset_of(&rows, 0), 0.0);
        // Item 20: two headings and 20 items above it.
        let top = 2.0 * HEADING_H + 20.0 * ITEM_H;
        assert_eq!(offset_of(&rows, 20), top - (MAX_H - ITEM_H) / 2.0);
    }

    #[test]
    fn keys_move_the_highlight_within_the_list() {
        assert_eq!(key(Named::ArrowDown, 3, 10), Key::To(4));
        assert_eq!(key(Named::ArrowDown, 9, 10), Key::To(9));
        assert_eq!(key(Named::ArrowUp, 0, 10), Key::To(0));
        assert_eq!(key(Named::PageDown, 5, 10), Key::To(9));
        assert_eq!(key(Named::PageUp, 5, 10), Key::To(0));
        assert_eq!((key(Named::Home, 5, 10), key(Named::End, 5, 10)), (Key::To(0), Key::To(9)));
        assert_eq!((key(Named::Enter, 5, 10), key(Named::Space, 5, 10)), (Key::Pick, Key::Pick));
        assert_eq!((key(Named::Escape, 5, 10), key(Named::Tab, 5, 10)), (Key::Close, Key::Close));
        assert_eq!(key(Named::ArrowLeft, 5, 10), Key::Ignore);
    }
}
