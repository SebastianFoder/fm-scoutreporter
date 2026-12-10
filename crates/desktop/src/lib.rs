//! Scout Reporter for Windows: a native iced app (no webview) that scans Football Manager's
//! database in-process with the reader and shows the scouting screens. Replaces the Electron app
//! in apps/desktop; see docs/native-desktop-plan.md and ARCHITECTURE.md.
//!
//! - `app`: the application (state, messages, header, scans, loads, settings, updates, window).
//! - `screens`: one module per screen, each with its own State, Message, update and view.
//! - `widgets`: the shared widgets (table, buttons, segmented control, panels, grade, pitch, ...).
//! - `ctx`: the app-wide state screens read; `datasets`: players, squad and staff from a scan.
//! - `theme`, `fonts`, `icons`, `i18n`, `rtl`: the look, the copy and right to left.
//! - `store`: the web app's localStorage keys in a JSON file; `electron_import`: the Electron
//!   app's settings copied in on the first start.
//! - `scan`, `update`, `paths`, `locale`, `tray`, `platform`, `work`: the native side.

pub mod app;
pub mod ctx;
pub mod datasets;
pub mod electron_import;
pub mod fonts;
pub mod i18n;
pub mod icons;
pub mod locale;
pub mod paths;
pub mod platform;
pub mod prefs;
pub mod rtl;
pub mod scan;
pub mod screens;
pub mod store;
pub mod theme;
pub mod tray;
pub mod update;
pub mod widgets;
pub mod work;

use iced::window;

use crate::app::App;
use crate::paths::AppPaths;

/// The window icon: the app icon, scaled down from the 512 px PNG.
fn window_icon() -> Option<window::Icon> {
    const PNG: &[u8] = include_bytes!("../../../apps/desktop/build/icon.png");
    const SIZE: usize = 64;
    let decoder = png::Decoder::new(std::io::Cursor::new(PNG));
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    let (w, h) = (info.width as usize, info.height as usize);
    let (sx, sy) = (w / SIZE, h / SIZE);
    if sx == 0 || sy == 0 {
        return window::icon::from_rgba(buf[..w * h * 4].to_vec(), w as u32, h as u32).ok();
    }
    // Box filter: each output pixel is the average of an sx by sy block.
    let mut out = vec![0u8; SIZE * SIZE * 4];
    for oy in 0..SIZE {
        for ox in 0..SIZE {
            let mut acc = [0u32; 4];
            for y in oy * sy..(oy + 1) * sy {
                let row = y * w * 4;
                for x in ox * sx..(ox + 1) * sx {
                    let i = row + x * 4;
                    for c in 0..4 {
                        acc[c] += buf[i + c] as u32;
                    }
                }
            }
            let n = (sx * sy) as u32;
            let o = (oy * SIZE + ox) * 4;
            for c in 0..4 {
                out[o + c] = (acc[c] / n) as u8;
            }
        }
    }
    window::icon::from_rgba(out, SIZE as u32, SIZE as u32).ok()
}

/// Start the app. Returns when it quits, or at once when another instance is running (that one
/// shows its window instead).
pub fn run() -> Result<(), String> {
    app::timing("main");
    // The software renderer by default: the window is up in under 100 ms instead of about 450 ms
    // (GPU setup) and uses about half the memory; a scroll frame costs 1-8 ms of drawing at
    // 1440 x 900 (scrollbench.sh, 10-12-2026). `ICED_BACKEND=wgpu` picks the GPU.
    if std::env::var_os("ICED_BACKEND").is_none() {
        // SAFETY: first thing in the process, before any other thread exists.
        unsafe { std::env::set_var("ICED_BACKEND", "tiny-skia") };
    }
    let paths = AppPaths::from_args(std::env::args());
    platform::set_app_user_model_id();
    platform::start_automation();
    // One instance per data folder, as Electron's lock: an instance with its own folder
    // (`--user-data-dir`, tests) runs alongside the installed app.
    let Some(_lock) = platform::single_instance(&paths.user_data) else { return Ok(()) };

    let window = window::Settings {
        size: iced::Size::new(1440.0, 900.0),
        min_size: Some(iced::Size::new(960.0, 600.0)),
        position: window::Position::Centered,
        icon: window_icon(),
        // Closing may only hide the window (keep running in the tray): the app decides.
        exit_on_close_request: false,
        ..Default::default()
    };
    // Test runs (`SR_HEADLESS`, automation builds only) keep the window off the screens and out of
    // the taskbar, so they never pop up in front of the user; PrintWindow still screenshots it.
    #[cfg(feature = "automation")]
    let window = if std::env::var_os("SR_HEADLESS").is_some() {
        window::Settings {
            position: window::Position::Specific(iced::Point::new(-32000.0, -32000.0)),
            platform_specific: window::settings::PlatformSpecific { skip_taskbar: true, ..Default::default() },
            ..window
        }
    } else {
        window
    };
    let settings = iced::Settings {
        id: Some(platform::APP_ID.to_string()),
        fonts: fonts::all(),
        default_font: fonts::REGULAR,
        default_text_size: iced::Pixels(theme::TEXT),
        antialiasing: true,
        vsync: true,
    };
    iced::application(move || App::boot(paths.clone()), App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .subscription(App::subscription)
        .settings(settings)
        .window(window)
        .run()
        .map_err(|e| e.to_string())
}
