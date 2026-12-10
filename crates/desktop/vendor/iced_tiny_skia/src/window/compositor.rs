use crate::core::{Color, Rectangle, Size};
use crate::graphics::compositor::{self, Information};
use crate::graphics::damage;
use crate::graphics::error::{self, Error};
use crate::graphics::{self, Shell, Viewport};
use crate::{Layer, Renderer, Settings};

use std::collections::VecDeque;
use std::num::NonZeroU32;

pub struct Compositor {
    context: softbuffer::Context<Box<dyn compositor::Display>>,
    settings: Settings,
}

pub struct Surface {
    window: softbuffer::Surface<
        Box<dyn compositor::Display>,
        Box<dyn compositor::Window>,
    >,
    clip_mask: tiny_skia::Mask,
    layer_stack: VecDeque<Vec<Layer>>,
    background_color: Color,
    max_age: u8,
}

impl crate::graphics::Compositor for Compositor {
    type Renderer = Renderer;
    type Surface = Surface;

    async fn with_backend(
        settings: graphics::Settings,
        display: impl compositor::Display,
        _compatible_window: impl compositor::Window,
        _shell: Shell,
        backend: Option<&str>,
    ) -> Result<Self, Error> {
        match backend {
            None | Some("tiny-skia") | Some("tiny_skia") => {
                Ok(new(settings.into(), display))
            }
            Some(backend) => Err(Error::GraphicsAdapterNotFound {
                backend: "tiny-skia",
                reason: error::Reason::DidNotMatch {
                    preferred_backend: backend.to_owned(),
                },
            }),
        }
    }

    fn create_renderer(&self) -> Self::Renderer {
        Renderer::new(
            self.settings.default_font,
            self.settings.default_text_size,
        )
    }

    fn create_surface<W: compositor::Window + Clone>(
        &mut self,
        window: W,
        width: u32,
        height: u32,
    ) -> Self::Surface {
        let window = softbuffer::Surface::new(
            &self.context,
            Box::new(window.clone()) as _,
        )
        .expect("Create softbuffer surface for window");

        let mut surface = Surface {
            window,
            clip_mask: tiny_skia::Mask::new(1, 1).expect("Create clip mask"),
            layer_stack: VecDeque::new(),
            background_color: Color::BLACK,
            max_age: 0,
        };

        if width > 0 && height > 0 {
            self.configure_surface(&mut surface, width, height);
        }

        surface
    }

    fn configure_surface(
        &mut self,
        surface: &mut Self::Surface,
        width: u32,
        height: u32,
    ) {
        surface
            .window
            .resize(
                NonZeroU32::new(width).expect("Non-zero width"),
                NonZeroU32::new(height).expect("Non-zero height"),
            )
            .expect("Resize surface");

        surface.clip_mask =
            tiny_skia::Mask::new(width, height).expect("Create clip mask");
        surface.layer_stack.clear();
    }

    fn information(&self) -> Information {
        Information {
            adapter: String::from("CPU"),
            backend: String::from("tiny-skia"),
        }
    }

    fn present(
        &mut self,
        renderer: &mut Self::Renderer,
        surface: &mut Self::Surface,
        viewport: &Viewport,
        background_color: Color,
        on_pre_present: impl FnOnce(),
    ) -> Result<(), compositor::SurfaceError> {
        present(
            renderer,
            surface,
            viewport,
            background_color,
            on_pre_present,
        )
    }

    fn screenshot(
        &mut self,
        renderer: &mut Self::Renderer,
        viewport: &Viewport,
        background_color: Color,
    ) -> Vec<u8> {
        screenshot(renderer, viewport, background_color)
    }
}

pub fn new(
    settings: Settings,
    display: impl compositor::Display,
) -> Compositor {
    #[allow(unsafe_code)]
    let context = softbuffer::Context::new(Box::new(display) as _)
        .expect("Create softbuffer context");

    Compositor { context, settings }
}

pub fn present(
    renderer: &mut Renderer,
    surface: &mut Surface,
    viewport: &Viewport,
    background_color: Color,
    on_pre_present: impl FnOnce(),
) -> Result<(), compositor::SurfaceError> {
    let physical_size = viewport.physical_size();
    // Scout Reporter patch: `SR_FRAME_LOG` prints what each frame costs (tests and benchmarks).
    let frame_log = frame_log_enabled().then(std::time::Instant::now);

    let mut buffer = surface
        .window
        .buffer_mut()
        .map_err(|_| compositor::SurfaceError::Lost)?;

    let last_layers = {
        let age = buffer.age();

        surface.max_age = surface.max_age.max(age);
        surface.layer_stack.truncate(surface.max_age as usize);

        if age > 0 {
            surface.layer_stack.get(age as usize - 1)
        } else {
            None
        }
    };

    let damage = last_layers
        .and_then(|last_layers| {
            (surface.background_color == background_color).then(|| {
                damage::diff(
                    last_layers,
                    renderer.layers(),
                    |layer| vec![layer.bounds],
                    Layer::damage,
                )
            })
        })
        .unwrap_or_else(|| vec![Rectangle::with_size(viewport.logical_size())]);

    if damage.is_empty() {
        if let Some(last_layers) = last_layers {
            surface.layer_stack.push_front(last_layers.clone());
        }
    } else {
        surface.layer_stack.push_front(renderer.layers().to_vec());
        surface.background_color = background_color;

        let damage = damage::group(
            damage,
            Rectangle::with_size(viewport.logical_size()),
        );
        // Scout Reporter patch: a scroll damages almost everything in many small pieces, and each
        // piece redraws every layer it touches (the window's background quad included). Past a few
        // pieces, or a good part of the window, one redraw of the whole window is much cheaper.
        let whole = Rectangle::with_size(viewport.logical_size());
        let damaged: f32 = damage.iter().map(Rectangle::area).sum();
        let damage = if damage.len() > 6 || damaged > whole.area() * 0.4 { vec![whole] } else { damage };

        let mut pixels = tiny_skia::PixmapMut::from_bytes(
            bytemuck::cast_slice_mut(&mut buffer),
            physical_size.width,
            physical_size.height,
        )
        .expect("Create pixel map");

        renderer.draw(
            &mut pixels,
            &mut surface.clip_mask,
            viewport,
            &damage,
            background_color,
        );
    }

    on_pre_present();
    let drawn = frame_log.map(|t| t.elapsed());
    let result = buffer.present().map_err(|_| compositor::SurfaceError::Lost);
    if let (Some(started), Some(drawn)) = (frame_log, drawn) {
        eprintln!(
            "[frame] {}x{} draw {:.2} ms, present {:.2} ms",
            physical_size.width,
            physical_size.height,
            drawn.as_secs_f64() * 1000.0,
            (started.elapsed() - drawn).as_secs_f64() * 1000.0
        );
    }
    result
}

/// Scout Reporter patch: what a frame's drawing spent per kind (clip masks, quads, primitives,
/// images, text), printed with SR_FRAME_LOG.
pub(crate) struct FrameProfile {
    last: Option<std::time::Instant>,
    spent: [f64; 5],
    pub layers: usize,
    pub quads: usize,
    pub images: usize,
    pub texts: usize,
}

impl FrameProfile {
    pub fn start() -> Self {
        Self { last: frame_log_enabled().then(std::time::Instant::now), spent: [0.0; 5], layers: 0, quads: 0, images: 0, texts: 0 }
    }

    /// Charge the time since the last mark to `kind` (None: not charged).
    pub fn mark(&mut self, kind: Option<usize>) {
        let Some(last) = self.last else { return };
        let now = std::time::Instant::now();
        if let Some(k) = kind {
            self.spent[k] += (now - last).as_secs_f64() * 1000.0;
        }
        self.last = Some(now);
    }

    /// Start timing one item (None when the log is off).
    pub fn slow_start(&self) -> Option<std::time::Instant> {
        self.last.map(|_| std::time::Instant::now())
    }

    /// Print the item when it took over 1 ms (SR_FRAME_LOG=slow).
    pub fn slow_end(&self, t0: Option<std::time::Instant>, what: impl FnOnce() -> String) {
        if let Some(t0) = t0 {
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            if ms > 1.0 && std::env::var("SR_FRAME_LOG").is_ok_and(|v| v == "slow") {
                eprintln!("[slow] {ms:.2} ms {}", what());
            }
        }
    }

    pub fn finish(&self) {
        if self.last.is_some() {
            let [mask, quads, prims, images, text] = self.spent;
            eprintln!(
                "[frame]   {} layers (masks {mask:.2} ms), {} quads {quads:.2} ms, primitives {prims:.2} ms, {} images {images:.2} ms, {} texts {text:.2} ms",
                self.layers, self.quads, self.images, self.texts
            );
        }
    }
}

/// Scout Reporter patch: whether `SR_FRAME_LOG` is set (read once).
fn frame_log_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SR_FRAME_LOG").is_some())
}

pub fn screenshot(
    renderer: &mut Renderer,
    viewport: &Viewport,
    background_color: Color,
) -> Vec<u8> {
    let size = viewport.physical_size();

    let mut offscreen_buffer: Vec<u32> =
        vec![0; size.width as usize * size.height as usize];

    let mut clip_mask = tiny_skia::Mask::new(size.width, size.height)
        .expect("Create clip mask");

    renderer.draw(
        &mut tiny_skia::PixmapMut::from_bytes(
            bytemuck::cast_slice_mut(&mut offscreen_buffer),
            size.width,
            size.height,
        )
        .expect("Create offscreen pixel map"),
        &mut clip_mask,
        viewport,
        &[Rectangle::with_size(Size::new(
            size.width as f32,
            size.height as f32,
        ))],
        background_color,
    );

    offscreen_buffer.iter().fold(
        Vec::with_capacity(offscreen_buffer.len() * 4),
        |mut acc, pixel| {
            const A_MASK: u32 = 0xFF_00_00_00;
            const R_MASK: u32 = 0x00_FF_00_00;
            const G_MASK: u32 = 0x00_00_FF_00;
            const B_MASK: u32 = 0x00_00_00_FF;

            let a = ((A_MASK & pixel) >> 24) as u8;
            let r = ((R_MASK & pixel) >> 16) as u8;
            let g = ((G_MASK & pixel) >> 8) as u8;
            let b = (B_MASK & pixel) as u8;

            acc.extend([r, g, b, a]);
            acc
        },
    )
}
