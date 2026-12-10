//! The software renderer (tiny-skia) keeps text inside the layer it was drawn in.
//!
//! A scrolled page is a layer clipped to the page's viewport; the header sits above it in the
//! window's base layer. Text the page draws near its top edge (a pick list's label, a canvas
//! label) must be cut at that edge, never painted over the header. These tests render a frame
//! headlessly through `iced_tiny_skia` and look at the pixels above the layer.

use iced_tiny_skia::Renderer;
use iced_tiny_skia::core::renderer::Renderer as _;
use iced_tiny_skia::core::text::{self, Paragraph as _, Renderer as _};
use iced_tiny_skia::core::{Color, Pixels, Point, Rectangle, Size, Vector, alignment};
use iced_tiny_skia::graphics::Viewport;
use iced_tiny_skia::graphics::text::Paragraph;
use scoutreporter_desktop::fonts;

const W: u32 = 240;
const H: u32 = 120;
/// The page layer starts here; everything above is the "header".
const TOP: f32 = 40.0;
/// How far the page is scrolled.
const SCROLL: f32 = 20.0;
/// Where the text's centre lands on screen: right on the layer's top edge, half in, half out.
const TEXT_Y: f32 = TOP;
const TEXT_SIZE: f32 = 24.0;
const LABEL: &str = "Hgjklm Player";

fn load_fonts() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let mut system = iced_tiny_skia::graphics::text::font_system().write().expect("font system");
        system.load_font(fonts::SOFIA_REGULAR.into());
    });
}

/// The page layer's bounds on screen, and the viewport a widget inside it gets (content
/// coordinates, as `scrollable` passes it).
fn page() -> (Rectangle, Rectangle) {
    let layer = Rectangle::new(Point::new(0.0, TOP), Size::new(W as f32, H as f32 - TOP));
    let viewport = Rectangle { y: layer.y + SCROLL, ..layer };
    (layer, viewport)
}

/// Draws `content` inside a scrolled page layer and renders the whole frame (or only `damage`).
fn render(content: impl FnOnce(&mut Renderer, Rectangle), damage: Option<Rectangle>) -> tiny_skia::Pixmap {
    load_fonts();
    let mut renderer = Renderer::new(fonts::REGULAR, Pixels(TEXT_SIZE));
    let (layer, viewport) = page();
    renderer.with_layer(layer, |renderer| {
        renderer.with_translation(Vector::new(0.0, -SCROLL), |renderer| content(renderer, viewport));
    });

    let mut pixmap = tiny_skia::Pixmap::new(W, H).expect("pixmap");
    // What the last frame left outside the damage: the header.
    pixmap.fill(tiny_skia::Color::WHITE);
    let mut mask = tiny_skia::Mask::new(W, H).expect("mask");
    let screen = Rectangle::with_size(Size::new(W as f32, H as f32));
    renderer.draw(
        &mut pixmap.as_mut(),
        &mut mask,
        &Viewport::with_physical_size(Size::new(W, H), 1.0),
        &[damage.unwrap_or(screen)],
        Color::WHITE,
    );
    pixmap
}

/// Inked (non-white) pixels in rows `from..to`.
fn ink(pixmap: &tiny_skia::Pixmap, from: u32, to: u32) -> usize {
    (from..to)
        .flat_map(|y| (0..W).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = pixmap.pixel(x, y).expect("pixel");
            p.red() < 250 || p.green() < 250 || p.blue() < 250
        })
        .count()
}

fn assert_clipped(pixmap: &tiny_skia::Pixmap, what: &str) {
    let above = ink(pixmap, 0, TOP as u32);
    let inside = ink(pixmap, TOP as u32, H);
    assert!(inside > 0, "{what}: the text was not drawn at all (no font?)");
    assert_eq!(above, 0, "{what}: {above} pixels of text above the layer (over the header)");
}

/// `fill_text` as a pick list draws its label: anchored at its centre line, clipped to the
/// viewport. The viewport equals the layer's bounds, which made the renderer skip clipping.
fn cached_text(renderer: &mut Renderer, viewport: Rectangle) {
    renderer.fill_text(
        text::Text {
            content: LABEL.to_owned(),
            bounds: Size::new(W as f32 - 20.0, TEXT_SIZE * 1.3),
            size: Pixels(TEXT_SIZE),
            line_height: text::LineHeight::default(),
            font: fonts::REGULAR,
            align_x: text::Alignment::Default,
            align_y: alignment::Vertical::Center,
            shaping: text::Shaping::Advanced,
            wrapping: text::Wrapping::None,
        },
        Point::new(10.0, TEXT_Y + SCROLL),
        Color::BLACK,
        viewport,
    );
}

#[test]
fn cached_text_is_clipped_to_its_layer() {
    assert_clipped(&render(cached_text, None), "fill_text, full redraw");
}

#[test]
fn cached_text_is_clipped_to_its_layer_on_a_partial_redraw() {
    // An incremental frame: only the page changed, so only the page is redrawn.
    let (layer, _) = page();
    assert_clipped(&render(cached_text, Some(layer)), "fill_text, page redrawn");
    // A damage area that spans the header and part of the page.
    let damage = Rectangle::new(Point::ORIGIN, Size::new(W as f32, TOP + 30.0));
    assert_clipped(&render(cached_text, Some(damage)), "fill_text, header and page redrawn");
}

#[test]
fn paragraph_is_clipped_to_its_layer() {
    load_fonts();
    // The layer holds a weak reference: the paragraph must outlive the frame, as a widget's does.
    let paragraph = Paragraph::with_text(text::Text {
        content: LABEL,
        bounds: Size::new(W as f32, f32::INFINITY),
        size: Pixels(TEXT_SIZE),
        line_height: text::LineHeight::default(),
        font: fonts::REGULAR,
        align_x: text::Alignment::Default,
        align_y: alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    });
    let top = TEXT_Y + SCROLL - paragraph.min_bounds().height / 2.0;
    let pixmap = render(
        |renderer, viewport| renderer.fill_paragraph(&paragraph, Point::new(10.0, top), Color::BLACK, viewport),
        None,
    );
    assert_clipped(&pixmap, "fill_paragraph");
}
