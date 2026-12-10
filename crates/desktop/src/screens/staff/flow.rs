//! A filter bar that wraps like the website's `flex flex-wrap items-end`: items fill lines from the
//! reading start (the right for right to left), sit on the line's bottom edge, and the last item can
//! be pushed to the line's end (`ms-auto`), on the last line when it fits there.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{Clipboard, Shell, overlay, renderer};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, mouse};

pub struct Flow<'a, M> {
    children: Vec<Element<'a, M>>,
    spacing: f32,
    line_spacing: f32,
    last_at_end: bool,
    rtl: bool,
}

/// `children` in reading order.
pub fn flow<'a, M>(children: Vec<Element<'a, M>>) -> Flow<'a, M> {
    Flow { children, spacing: 0.0, line_spacing: 0.0, last_at_end: false, rtl: false }
}

impl<M> Flow<'_, M> {
    /// Space between items on a line, and between lines.
    pub fn spacing(mut self, between: f32, lines: f32) -> Self {
        self.spacing = between;
        self.line_spacing = lines;
        self
    }

    /// The last item at the end of its line.
    pub fn last_at_end(mut self) -> Self {
        self.last_at_end = true;
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }
}

/// Where items go: x from the reading start and the line, for sizes `sizes` in a width `max`.
fn place(sizes: &[Size], max: f32, spacing: f32, last_at_end: bool) -> Vec<(f32, usize)> {
    let mut out = Vec::with_capacity(sizes.len());
    let (mut x, mut line) = (0.0, 0);
    for (i, s) in sizes.iter().enumerate() {
        if x > 0.0 && x + s.width > max {
            line += 1;
            x = 0.0;
        }
        let at_end = last_at_end && i + 1 == sizes.len();
        out.push((if at_end { (max - s.width).max(x) } else { x }, line));
        x += s.width + spacing;
    }
    out
}

impl<'a, M> Widget<M, Theme, Renderer> for Flow<'a, M> {
    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let max = limits.max().width;
        let child_limits = layout::Limits::new(Size::ZERO, Size::new(max, f32::INFINITY));
        let mut nodes: Vec<layout::Node> = self.children.iter_mut().zip(&mut tree.children).map(|(c, t)| c.as_widget_mut().layout(t, renderer, &child_limits)).collect();
        let sizes: Vec<Size> = nodes.iter().map(layout::Node::size).collect();
        let spots = place(&sizes, max, self.spacing, self.last_at_end);
        let lines = spots.last().map_or(0, |s| s.1 + 1);
        let mut heights = vec![0.0f32; lines];
        for (s, (_, line)) in sizes.iter().zip(&spots) {
            heights[*line] = heights[*line].max(s.height);
        }
        let mut tops = Vec::with_capacity(lines);
        let mut y = 0.0;
        for h in &heights {
            tops.push(y);
            y += h + self.line_spacing;
        }
        let height = if lines == 0 { 0.0 } else { y - self.line_spacing };
        for ((node, s), (x, line)) in nodes.iter_mut().zip(&sizes).zip(&spots) {
            let x = if self.rtl { max - x - s.width } else { *x };
            // Bottom of the line (`items-end`).
            node.move_to_mut((x, tops[*line] + heights[*line] - s.height));
        }
        layout::Node::with_children(Size::new(max, height), nodes)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            for ((child, state), layout) in self.children.iter_mut().zip(&mut tree.children).zip(layout.children()) {
                child.as_widget_mut().operate(state, layout, renderer, operation);
            }
        });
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
        for ((child, state), layout) in self.children.iter_mut().zip(&mut tree.children).zip(layout.children()) {
            child.as_widget_mut().update(state, event, layout, cursor, renderer, clipboard, shell, viewport);
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((child, state), layout)| child.as_widget().mouse_interaction(state, layout, cursor, viewport, renderer))
            .max()
            .unwrap_or_default()
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        for ((child, state), layout) in self.children.iter().zip(&tree.children).zip(layout.children()) {
            child.as_widget().draw(state, renderer, theme, style, layout, cursor, viewport);
        }
    }

    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        overlay::from_children(&mut self.children, tree, layout, renderer, viewport, translation)
    }
}

impl<'a, M: 'a> From<Flow<'a, M>> for Element<'a, M> {
    fn from(f: Flow<'a, M>) -> Self {
        Element::new(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_and_pushes_the_last_item_to_the_end() {
        let s = |w: f32| Size::new(w, 10.0);
        // All on one line: the last one at the end.
        assert_eq!(place(&[s(100.0), s(100.0), s(50.0)], 400.0, 10.0, true), vec![(0.0, 0), (110.0, 0), (350.0, 0)]);
        // The third does not fit: a new line, at its end.
        assert_eq!(place(&[s(100.0), s(250.0), s(100.0)], 400.0, 10.0, true), vec![(0.0, 0), (110.0, 0), (300.0, 1)]);
        // Without the flag, lines start at the start.
        assert_eq!(place(&[s(300.0), s(300.0)], 400.0, 10.0, false), vec![(0.0, 0), (0.0, 1)]);
    }
}
