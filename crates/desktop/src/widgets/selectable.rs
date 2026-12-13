//! Text the user can select and copy, as on the website: drag to select, double-click for a word,
//! triple-click for the whole text, Ctrl+C to copy, an I-beam cursor on hover. It wraps an ordinary
//! [`Text`] (so it looks and lays out exactly the same) and draws the selection behind it.
//!
//! ```ignore
//! widgets::selectable(text(&player.name).size(28.0).font(fonts::BOLD))
//! ```
//!
//! One selection at a time: pressing the mouse anywhere else clears it. A selection does not run
//! from one text into the next (each label and value is its own text).

use iced::advanced::clipboard;
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::paragraph::Plain;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, renderer};
use iced::advanced::{Renderer as _, text::Paragraph as _};
use iced::keyboard::{self, Key};
use iced::advanced::mouse::{self, click};
use iced::widget::Text;
use iced::{Background, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme};
use iced_graphics::text::Paragraph;
use iced_graphics::text::cosmic_text::{Buffer, Cursor};
use unicode_segmentation::UnicodeSegmentation;

use crate::theme;

/// `text`, selectable.
pub fn selectable<'a, M: 'a>(text: Text<'a>) -> Element<'a, M> {
    Element::new(Selectable { text: text.into() })
}

// The renderer's paragraph is iced_graphics' (both backends), whose cosmic-text buffer has the
// lines as laid out. This does not compile if that changes.
const _: fn(<Renderer as iced::advanced::text::Renderer>::Paragraph) -> Paragraph = |p| p;

struct Selectable<'a> {
    text: Element<'a, (), Theme, Renderer>,
}

#[derive(Default)]
struct State {
    /// Where the selection started and where it ends now (either order).
    anchor: Option<Cursor>,
    head: Option<Cursor>,
    dragging: bool,
    last_click: Option<mouse::Click>,
    /// The text the selection belongs to (a new player clears it).
    content: String,
}

impl State {
    fn range(&self) -> Option<(Cursor, Cursor)> {
        let (a, b) = (self.anchor?, self.head?);
        let (a, b) = if (a.line, a.index) <= (b.line, b.index) { (a, b) } else { (b, a) };
        ((a.line, a.index) != (b.line, b.index)).then_some((a, b))
    }

    fn clear(&mut self) -> bool {
        let had = self.range().is_some();
        self.anchor = None;
        self.head = None;
        self.dragging = false;
        had
    }
}

fn paragraph(tree: &Tree) -> &Paragraph {
    tree.children[0].state.downcast_ref::<Plain<Paragraph>>().raw()
}

/// Where the text starts on screen (as the Text widget draws it).
fn origin(paragraph: &Paragraph, bounds: Rectangle) -> Point {
    bounds.anchor(paragraph.min_bounds(), paragraph.align_x(), paragraph.align_y())
}

/// The text position under a point, clamped into the text (a drag may leave it).
fn hit(buffer: &Buffer, size: Size, at: Point) -> Option<Cursor> {
    let y = at.y.clamp(0.0, (size.height - 0.5).max(0.0));
    if at.y < 0.0 {
        return Some(Cursor::new(0, 0));
    }
    if at.y > size.height {
        let last = buffer.lines.len().checked_sub(1)?;
        return Some(Cursor::new(last, buffer.lines[last].text().len()));
    }
    buffer.hit(at.x.max(0.0), y)
}

fn line_text(buffer: &Buffer, line: usize) -> &str {
    buffer.lines.get(line).map(|l| l.text()).unwrap_or("")
}

/// The word (or the run of spaces or punctuation) around a position.
fn word_at(buffer: &Buffer, c: Cursor) -> (Cursor, Cursor) {
    let text = line_text(buffer, c.line);
    for (start, word) in text.split_word_bound_indices() {
        let end = start + word.len();
        if c.index < end || end == text.len() {
            return (Cursor::new(c.line, start), Cursor::new(c.line, end));
        }
    }
    (Cursor::new(c.line, 0), Cursor::new(c.line, text.len()))
}

fn selected_text(buffer: &Buffer, a: Cursor, b: Cursor) -> String {
    let mut out = String::new();
    for line in a.line..=b.line {
        let text = line_text(buffer, line);
        let from = if line == a.line { a.index.min(text.len()) } else { 0 };
        let to = if line == b.line { b.index.min(text.len()) } else { text.len() };
        if line > a.line {
            out.push('\n');
        }
        out.push_str(text.get(from..to).unwrap_or(""));
    }
    out
}

impl<M> Widget<M, Theme, Renderer> for Selectable<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.text)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.text));
    }

    fn size(&self) -> Size<Length> {
        self.text.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.text.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let node = self.text.as_widget_mut().layout(&mut tree.children[0], renderer, limits);
        let content = tree.children[0].state.downcast_ref::<Plain<Paragraph>>().content();
        let state = tree.state.downcast_mut::<State>();
        if state.content != content {
            state.clear();
            state.last_click = None;
            state.content = content.to_string();
        }
        node
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.text.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let p = paragraph(tree).clone();
        let buffer = p.buffer();
        let size = p.min_bounds();
        let at = |pos: Point| {
            let o = origin(&p, bounds);
            Point::new(pos.x - o.x, pos.y - o.y)
        };
        let state = tree.state.downcast_mut::<State>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(pos) = cursor.position_over(bounds) else {
                    state.last_click = None;
                    if state.clear() {
                        shell.request_redraw();
                    }
                    return;
                };
                let Some(c) = hit(buffer, size, at(pos)) else { return };
                let click = mouse::Click::new(pos, mouse::Button::Left, state.last_click);
                state.last_click = Some(click);
                match click.kind() {
                    click::Kind::Single => {
                        state.anchor = Some(c);
                        state.head = Some(c);
                        state.dragging = true;
                    }
                    click::Kind::Double => {
                        let (a, b) = word_at(buffer, c);
                        state.anchor = Some(a);
                        state.head = Some(b);
                        state.dragging = false;
                    }
                    click::Kind::Triple => {
                        let last = buffer.lines.len().saturating_sub(1);
                        state.anchor = Some(Cursor::new(0, 0));
                        state.head = Some(Cursor::new(last, line_text(buffer, last).len()));
                        state.dragging = false;
                    }
                }
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if state.dragging => {
                if let Some(c) = hit(buffer, size, at(*position))
                    && state.head != Some(c)
                {
                    state.head = Some(c);
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => state.dragging = false,
            Event::Keyboard(keyboard::Event::KeyPressed { key: Key::Character(k), modifiers, .. }) if modifiers.command() && k.as_str() == "c" => {
                if let Some((a, b)) = state.range() {
                    clipboard.write(clipboard::Kind::Standard, selected_text(buffer, a, b));
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(&self, _tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _viewport: &Rectangle, _renderer: &Renderer) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) { mouse::Interaction::Text } else { mouse::Interaction::default() }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        if let Some((a, b)) = tree.state.downcast_ref::<State>().range() {
            let p = paragraph(tree);
            let o = origin(p, layout.bounds());
            let color = theme::alpha(theme::colors(theme).series1, 0.35);
            for run in p.buffer().layout_runs() {
                if run.line_i < a.line || run.line_i > b.line {
                    continue;
                }
                // An empty line inside the selection still shows a sliver, as in a browser.
                let (x, w) = run.highlight(a, b).unwrap_or((0.0, if run.line_i < b.line { 4.0 } else { 0.0 }));
                if w <= 0.0 {
                    continue;
                }
                let r = Rectangle::new(Point::new(o.x + x, o.y + run.line_top), Size::new(w, run.line_height));
                renderer.fill_quad(renderer::Quad { bounds: r, ..Default::default() }, Background::Color(color));
            }
        }
        self.text.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::keyboard::{Location, Modifiers, key};
    use iced::widget::text;
    use iced::{Pixels, Vector};
    use iced_graphics::text::cosmic_text::Affinity;

    fn cursor(line: usize, index: usize) -> Cursor {
        Cursor { line, index, affinity: Affinity::After }
    }

    #[test]
    fn the_range_is_ordered_and_empty_is_none() {
        let mut s = State { anchor: Some(cursor(1, 4)), head: Some(cursor(0, 2)), ..State::default() };
        assert_eq!(s.range().map(|(a, b)| (a.line, a.index, b.line, b.index)), Some((0, 2, 1, 4)));
        s.head = Some(cursor(1, 4));
        assert!(s.range().is_none());
        assert!(!s.clear());
    }

    #[derive(Default)]
    struct Board(Option<String>);

    impl Clipboard for Board {
        fn read(&self, _kind: clipboard::Kind) -> Option<String> {
            self.0.clone()
        }
        fn write(&mut self, _kind: clipboard::Kind, contents: String) {
            self.0 = Some(contents);
        }
    }

    /// The widget over a real text layout (the software renderer's fonts), driven by events.
    struct Harness {
        widget: Selectable<'static>,
        tree: Tree,
        node: layout::Node,
        renderer: Renderer,
        board: Board,
    }

    const AT: Vector = Vector::new(10.0, 20.0);

    impl Harness {
        fn new(content: &'static str) -> Harness {
            {
                let mut system = iced_graphics::text::font_system().write().expect("font system");
                system.load_font(crate::fonts::SOFIA_REGULAR.into());
            }
            let renderer = Renderer::Secondary(iced_tiny_skia::Renderer::new(crate::fonts::REGULAR, Pixels(16.0)));
            let mut widget = Selectable { text: text(content).size(16).into() };
            let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
            let node = Widget::<(), Theme, Renderer>::layout(&mut widget, &mut tree, &renderer, &layout::Limits::new(Size::ZERO, Size::new(400.0, 100.0))).translate(AT);
            Harness { widget, tree, node, renderer, board: Board::default() }
        }

        fn bounds(&self) -> Rectangle {
            self.node.bounds()
        }

        fn send(&mut self, event: Event, at: Option<Point>) {
            let mut messages: Vec<()> = Vec::new();
            let mut shell = Shell::new(&mut messages);
            let cursor = at.map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available);
            let viewport = Rectangle::new(Point::ORIGIN, Size::new(800.0, 600.0));
            Widget::<(), Theme, Renderer>::update(&mut self.widget, &mut self.tree, &event, Layout::new(&self.node), cursor, &self.renderer, &mut self.board, &mut shell, &viewport);
        }

        fn press(&mut self, at: Point) {
            self.send(Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)), Some(at));
            self.send(Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)), Some(at));
        }

        fn copy(&mut self) -> Option<String> {
            self.board.0 = None;
            let c = Key::Character("c".into());
            let event = keyboard::Event::KeyPressed {
                key: c.clone(),
                modified_key: c,
                physical_key: key::Physical::Code(key::Code::KeyC),
                location: Location::Standard,
                modifiers: Modifiers::CTRL,
                text: None,
                repeat: false,
            };
            self.send(Event::Keyboard(event), None);
            self.board.0.clone()
        }

        /// A point on the text's line, `x` pixels from its start.
        fn on_text(&self, x: f32) -> Point {
            let b = self.bounds();
            Point::new(b.x + x, b.center_y())
        }
    }

    #[test]
    fn drag_selects_and_ctrl_c_copies() {
        let mut h = Harness::new("Jelani Ndi Hansen");
        assert_eq!(h.copy(), None, "nothing selected yet");
        let start = h.on_text(0.5);
        h.send(Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)), Some(start));
        // Drag past the end of the text (and out of the widget): up to the end.
        let end = Point::new(h.bounds().x + 600.0, h.bounds().y + 200.0);
        h.send(Event::Mouse(mouse::Event::CursorMoved { position: end }), Some(end));
        h.send(Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)), Some(end));
        assert_eq!(h.copy().as_deref(), Some("Jelani Ndi Hansen"));
        // A press elsewhere clears it.
        h.press(Point::new(700.0, 500.0));
        assert_eq!(h.copy(), None);
    }

    #[test]
    fn double_click_selects_a_word_and_triple_click_everything() {
        let mut h = Harness::new("Jelani Ndi Hansen");
        let w = h.bounds().width;
        // Somewhere inside "Ndi", the middle word.
        let mid = h.on_text(w * 0.5);
        h.press(mid);
        h.press(mid);
        assert_eq!(h.copy().as_deref(), Some("Ndi"));
        h.press(mid);
        assert_eq!(h.copy().as_deref(), Some("Jelani Ndi Hansen"));
    }

    /// Pixels in the widget's bounds that are not the white background, after drawing it.
    fn tinted(h: &mut Harness) -> usize {
        let theme = Theme::Light;
        let style = renderer::Style { text_color: iced::Color::BLACK };
        let viewport = Rectangle::new(Point::ORIGIN, Size::new(800.0, 600.0));
        Widget::<(), Theme, Renderer>::draw(&h.widget, &h.tree, &mut h.renderer, &theme, &style, Layout::new(&h.node), mouse::Cursor::Unavailable, &viewport);
        let Renderer::Secondary(r) = &mut h.renderer else { unreachable!() };
        let (w, ht) = (400u32, 100u32);
        let mut pixmap = tiny_skia::Pixmap::new(w, ht).expect("pixmap");
        let mut mask = tiny_skia::Mask::new(w, ht).expect("mask");
        let screen = Rectangle::with_size(Size::new(w as f32, ht as f32));
        r.draw(&mut pixmap.as_mut(), &mut mask, &iced_graphics::Viewport::with_physical_size(Size::new(w, ht), 1.0), &[screen], iced::Color::WHITE);
        let b = h.bounds();
        (b.y as u32..(b.y + b.height) as u32)
            .flat_map(|y| (b.x as u32..(b.x + b.width) as u32).map(move |x| (x, y)))
            .filter(|&(x, y)| pixmap.pixel(x, y).is_some_and(|p| p.red() < 250 || p.green() < 250 || p.blue() < 250))
            .count()
    }

    #[test]
    fn the_selection_is_drawn_over_the_text() {
        let mut h = Harness::new("Jelani Ndi Hansen");
        let plain = tinted(&mut h);
        let area = (h.bounds().width * h.bounds().height) as usize;
        assert!(plain > 0 && plain < area / 2, "the text alone inks a part of its box: {plain} of {area}");
        let mid = h.on_text(1.0);
        h.press(mid);
        h.press(mid);
        h.press(mid);
        let selected = tinted(&mut h);
        assert!(selected > area * 9 / 10, "the selection fills the text's box: {selected} of {area}");
    }

    #[test]
    fn a_new_text_clears_the_selection() {
        let mut h = Harness::new("Jelani Ndi");
        let mid = h.on_text(5.0);
        h.press(mid);
        h.press(mid);
        assert!(h.copy().is_some());
        h.widget = Selectable { text: text("Neo Telle").size(16).into() };
        Widget::<(), Theme, Renderer>::diff(&h.widget, &mut h.tree);
        let _ = Widget::<(), Theme, Renderer>::layout(&mut h.widget, &mut h.tree, &h.renderer, &layout::Limits::new(Size::ZERO, Size::new(400.0, 100.0)));
        assert_eq!(h.copy(), None);
    }
}
