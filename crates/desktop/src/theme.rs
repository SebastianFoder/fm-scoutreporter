//! The website's colours (packages/core/themes.ts and packages/ui/styles/globals.css) for light
//! and dark, as iced themes, plus the style functions every widget uses.
//!
//! Colours are given in OKLCH as on the website and converted to sRGB once. Style functions take
//! iced's `&Theme` and look the full palette up with [`colors`], so they can be passed as plain
//! `fn`s: `button(..).style(theme::button_outline)`.

use std::sync::LazyLock;

use iced::widget::{button, checkbox, container, pick_list, progress_bar, scrollable, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector, border, overlay};

/// What the user picked (stored under the web app's "theme" key: "light", "dark", or unset).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    /// From the stored value; anything else follows the system, as on the website.
    pub fn from_stored(value: Option<&str>) -> ThemeChoice {
        match value {
            Some("light") => ThemeChoice::Light,
            Some("dark") => ThemeChoice::Dark,
            _ => ThemeChoice::System,
        }
    }

    /// The stored value; None removes the key (follow the system).
    pub fn stored(self) -> Option<&'static str> {
        match self {
            ThemeChoice::System => None,
            ThemeChoice::Light => Some("light"),
            ThemeChoice::Dark => Some("dark"),
        }
    }

    pub fn is_dark(self, system_dark: bool) -> bool {
        match self {
            ThemeChoice::System => system_dark,
            ThemeChoice::Light => false,
            ThemeChoice::Dark => true,
        }
    }
}

/// A background colour and the text colour that sits on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub fill: Color,
    pub ink: Color,
}

/// Grade stamp colours for one letter tier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grade {
    pub fill: Color,
    pub ink: Color,
    /// Neighbouring hue, for the gradient.
    pub shift: Color,
}

/// Every colour of one theme, named as in globals.css (`paper` is the page background, `ink` the
/// text, `line` the borders, `accent` the primary colour).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    pub dark: bool,
    pub paper: Color,
    pub surface: Color,
    pub line: Color,
    pub ink: Color,
    pub muted: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub positive: Color,
    pub on_positive: Color,
    pub chrome: Color,
    pub on_chrome: Color,
    pub series1: Color,
    pub red: Band,
    pub gold: Band,
    pub silver: Band,
    pub bronze: Band,
    pub attr_excellent: Band,
    pub attr_good: Band,
    pub attr_average: Band,
    pub attr_low: Band,
    pub grade_s: Grade,
    pub grade_a: Grade,
    pub grade_b: Grade,
    pub grade_c: Grade,
    pub grade_d: Grade,
    pub grade_f: Grade,
}

/// OKLCH (lightness 0..1, chroma, hue in degrees) to sRGB, clamped to the gamut.
pub fn oklch(l: f32, c: f32, h: f32) -> Color {
    oklch_a(l, c, h, 1.0)
}

pub fn oklch_a(l: f32, c: f32, h: f32, alpha: f32) -> Color {
    let (hs, hc) = h.to_radians().sin_cos();
    let (a, b) = (c * hc, c * hs);
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    let r = 4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_94 * s3;
    let g = -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_38 * s3;
    let bl = -0.004_196_086_3 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3;
    let enc = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        if x <= 0.003_130_8 { 12.92 * x } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
    };
    Color { r: enc(r), g: enc(g), b: enc(bl), a: alpha }
}

/// `color` at `alpha` (Tailwind's `bg-accent/8` is `alpha(accent, 0.08)`).
pub fn alpha(color: Color, alpha: f32) -> Color {
    Color { a: color.a * alpha, ..color }
}

/// `top` over `bottom` (both opaque results), for tints that must not show what is behind.
pub fn mix(bottom: Color, top: Color, amount: f32) -> Color {
    let t = amount.clamp(0.0, 1.0);
    Color {
        r: bottom.r + (top.r - bottom.r) * t,
        g: bottom.g + (top.g - bottom.g) * t,
        b: bottom.b + (top.b - bottom.b) * t,
        a: 1.0,
    }
}

const WHITE: (f32, f32, f32) = (1.0, 0.0, 0.0);

fn c((l, ch, h): (f32, f32, f32)) -> Color {
    oklch(l, ch, h)
}

fn band(fill: (f32, f32, f32), ink: (f32, f32, f32)) -> Band {
    Band { fill: c(fill), ink: c(ink) }
}

fn grade(fill: (f32, f32, f32), ink: (f32, f32, f32), shift: (f32, f32, f32)) -> Grade {
    Grade { fill: c(fill), ink: c(ink), shift: c(shift) }
}

/// themes.ts `THEMES.light`.
pub static LIGHT: LazyLock<Colors> = LazyLock::new(|| Colors {
    dark: false,
    paper: c((0.968, 0.003, 250.0)),
    surface: c(WHITE),
    line: c((0.885, 0.006, 250.0)),
    ink: c((0.235, 0.012, 255.0)),
    muted: c((0.52, 0.012, 255.0)),
    accent: c((0.42, 0.12, 255.0)),
    on_accent: c(WHITE),
    positive: c((0.5, 0.12, 150.0)),
    on_positive: c(WHITE),
    chrome: c((0.25, 0.035, 255.0)),
    on_chrome: c((0.97, 0.005, 255.0)),
    series1: c((0.58, 0.15, 255.0)),
    red: band((0.55, 0.19, 27.0), WHITE),
    gold: band((0.83, 0.14, 88.0), (0.25, 0.04, 88.0)),
    silver: band((0.86, 0.008, 255.0), (0.25, 0.01, 255.0)),
    bronze: band((0.7, 0.11, 55.0), (0.2, 0.03, 55.0)),
    attr_excellent: band((0.53, 0.12, 150.0), WHITE),
    attr_good: band((0.82, 0.08, 150.0), (0.235, 0.012, 255.0)),
    attr_average: band((0.945, 0.025, 150.0), (0.235, 0.012, 255.0)),
    attr_low: Band { fill: Color::TRANSPARENT, ink: c((0.52, 0.012, 255.0)) },
    grade_s: grade((0.45, 0.2, 300.0), WHITE, (0.45, 0.2, 335.0)),
    grade_a: grade((0.5, 0.13, 150.0), WHITE, (0.5, 0.12, 175.0)),
    grade_b: grade((0.8, 0.15, 128.0), (0.22, 0.04, 128.0), (0.8, 0.15, 112.0)),
    grade_c: grade((0.86, 0.14, 92.0), (0.25, 0.04, 88.0), (0.86, 0.14, 80.0)),
    grade_d: grade((0.74, 0.15, 58.0), (0.2, 0.04, 55.0), (0.74, 0.15, 45.0)),
    grade_f: grade((0.55, 0.19, 27.0), WHITE, (0.55, 0.19, 12.0)),
});

/// themes.ts `THEMES.dark`.
pub static DARK: LazyLock<Colors> = LazyLock::new(|| Colors {
    dark: true,
    paper: c((0.165, 0.008, 255.0)),
    surface: c((0.205, 0.01, 255.0)),
    line: c((0.3, 0.012, 255.0)),
    ink: c((0.93, 0.005, 255.0)),
    muted: c((0.68, 0.01, 255.0)),
    accent: c((0.74, 0.11, 255.0)),
    on_accent: c((0.18, 0.02, 255.0)),
    positive: c((0.75, 0.14, 150.0)),
    on_positive: c((0.17, 0.03, 150.0)),
    chrome: c((0.13, 0.012, 255.0)),
    on_chrome: c((0.95, 0.005, 255.0)),
    series1: c((0.63, 0.15, 255.0)),
    red: band((0.62, 0.19, 27.0), (0.15, 0.02, 27.0)),
    gold: band((0.82, 0.14, 88.0), (0.2, 0.04, 88.0)),
    silver: band((0.8, 0.008, 255.0), (0.2, 0.01, 255.0)),
    bronze: band((0.68, 0.11, 55.0), (0.16, 0.03, 55.0)),
    attr_excellent: band((0.75, 0.13, 150.0), (0.18, 0.03, 150.0)),
    attr_good: band((0.48, 0.09, 150.0), WHITE),
    attr_average: band((0.32, 0.045, 150.0), (0.93, 0.005, 255.0)),
    attr_low: Band { fill: Color::TRANSPARENT, ink: c((0.66, 0.01, 255.0)) },
    grade_s: grade((0.68, 0.17, 300.0), (0.16, 0.04, 300.0), (0.68, 0.17, 335.0)),
    grade_a: grade((0.72, 0.15, 150.0), (0.17, 0.03, 150.0), (0.72, 0.13, 175.0)),
    grade_b: grade((0.82, 0.15, 128.0), (0.2, 0.04, 128.0), (0.82, 0.15, 112.0)),
    grade_c: grade((0.85, 0.14, 92.0), (0.22, 0.04, 88.0), (0.85, 0.14, 80.0)),
    grade_d: grade((0.74, 0.15, 58.0), (0.18, 0.04, 55.0), (0.74, 0.15, 45.0)),
    grade_f: grade((0.64, 0.19, 27.0), (0.15, 0.02, 27.0), (0.64, 0.19, 12.0)),
});

fn iced_theme(colors: &Colors, name: &'static str) -> Theme {
    Theme::custom(
        name,
        iced::theme::Palette {
            background: colors.paper,
            text: colors.ink,
            primary: colors.accent,
            success: colors.positive,
            warning: colors.gold.fill,
            danger: colors.red.fill,
        },
    )
}

static LIGHT_THEME: LazyLock<Theme> = LazyLock::new(|| iced_theme(&LIGHT, "Scout Reporter light"));
static DARK_THEME: LazyLock<Theme> = LazyLock::new(|| iced_theme(&DARK, "Scout Reporter dark"));

/// The iced theme for light or dark (built once; cloning is cheap).
pub fn theme(dark: bool) -> Theme {
    if dark { DARK_THEME.clone() } else { LIGHT_THEME.clone() }
}

/// The full palette of the theme in use.
pub fn colors(theme: &Theme) -> &'static Colors {
    if theme.extended_palette().is_dark { &DARK } else { &LIGHT }
}

// ---------- sizes (globals.css and the components' Tailwind classes) ----------

/// Body text (15px on the website).
pub const TEXT: f32 = 15.0;
/// Secondary text (`text-[13px]`).
pub const SMALL: f32 = 13.0;
/// Table headers, badges (`text-[12px]`).
pub const TINY: f32 = 12.0;
/// `text-sm`.
pub const SM: f32 = 14.0;
/// Page titles (`text-[1.6rem]`).
pub const TITLE: f32 = 25.6;
/// `.section-title` (0.95rem).
pub const SECTION: f32 = 15.2;
/// Line spacing of paragraphs (the website's `line-height: 1.5`; iced's default is 1.3). Use it
/// for any text that can wrap: `text(..).line_height(theme::LEADING)`.
pub const LEADING: f32 = 1.5;
/// Corner radius of panels and buttons (6px).
pub const RADIUS: f32 = 6.0;

// ---------- containers ----------

/// The page background.
pub fn page(theme: &Theme) -> container::Style {
    let c = colors(theme);
    container::Style { background: Some(c.paper.into()), text_color: Some(c.ink), ..Default::default() }
}

/// `.panel`: surface, 1px border, 6px corners.
pub fn panel(theme: &Theme) -> container::Style {
    let c = colors(theme);
    container::Style {
        background: Some(c.surface.into()),
        border: Border { color: c.line, width: 1.0, radius: RADIUS.into() },
        text_color: Some(c.ink),
        ..Default::default()
    }
}

/// The dark app bar.
pub fn chrome(theme: &Theme) -> container::Style {
    let c = colors(theme);
    container::Style { background: Some(c.chrome.into()), text_color: Some(c.on_chrome), ..Default::default() }
}

/// A 1px horizontal rule in the border colour (a container of height 1).
pub fn divider(theme: &Theme) -> container::Style {
    container::Style { background: Some(colors(theme).line.into()), ..Default::default() }
}

/// The update banner: `bg-accent/8` under the header.
pub fn banner(theme: &Theme) -> container::Style {
    let c = colors(theme);
    container::Style { background: Some(mix(c.paper, c.accent, 0.08).into()), text_color: Some(c.ink), ..Default::default() }
}

/// `Notice`: gold border on a light gold tint.
pub fn notice(theme: &Theme) -> container::Style {
    let c = colors(theme);
    container::Style {
        background: Some(mix(c.paper, c.gold.fill, 0.12).into()),
        border: Border { color: c.gold.fill, width: 1.0, radius: RADIUS.into() },
        text_color: Some(c.ink),
        ..Default::default()
    }
}

/// An error box: red border on a red tint.
pub fn alert(theme: &Theme) -> container::Style {
    let c = colors(theme);
    container::Style {
        background: Some(mix(c.paper, c.red.fill, 0.08).into()),
        border: Border { color: c.red.fill, width: 1.0, radius: RADIUS.into() },
        text_color: Some(c.ink),
        ..Default::default()
    }
}

/// A plain status box: surface with a border.
pub fn status_box(theme: &Theme) -> container::Style {
    panel(theme)
}

/// The "In use" badge: `bg-accent/12 text-accent`.
pub fn badge_accent(theme: &Theme) -> container::Style {
    let c = colors(theme);
    container::Style {
        background: Some(alpha(c.accent, 0.12).into()),
        text_color: Some(c.accent),
        border: border::rounded(4),
        ..Default::default()
    }
}

/// Table header row: `bg-paper text-muted`.
pub fn table_header(theme: &Theme) -> container::Style {
    let c = colors(theme);
    container::Style {
        background: Some(c.paper.into()),
        text_color: Some(c.muted),
        border: Border { color: c.line, width: 0.0, radius: 0.0.into() },
        ..Default::default()
    }
}

/// A modal's dimmed backdrop.
pub fn backdrop(_theme: &Theme) -> container::Style {
    container::Style { background: Some(Color { a: 0.45, ..Color::BLACK }.into()), ..Default::default() }
}

/// A floating surface (modal, side panel): panel with a shadow.
pub fn floating(theme: &Theme) -> container::Style {
    let c = colors(theme);
    container::Style {
        background: Some(c.surface.into()),
        border: Border { color: c.line, width: 1.0, radius: RADIUS.into() },
        shadow: Shadow { color: Color { a: 0.25, ..Color::BLACK }, offset: Vector::new(0.0, 8.0), blur_radius: 24.0 },
        text_color: Some(c.ink),
        ..Default::default()
    }
}

/// A side panel docked to an edge: surface, border on the inner edge only (drawn by the caller).
pub fn side_panel(theme: &Theme) -> container::Style {
    let c = colors(theme);
    container::Style {
        background: Some(c.surface.into()),
        shadow: Shadow { color: Color { a: 0.2, ..Color::BLACK }, offset: Vector::ZERO, blur_radius: 20.0 },
        text_color: Some(c.ink),
        ..Default::default()
    }
}

// ---------- text colours ----------

pub fn ink(theme: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style { color: Some(colors(theme).ink) }
}

pub fn muted(theme: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style { color: Some(colors(theme).muted) }
}

pub fn accent_text(theme: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style { color: Some(colors(theme).accent) }
}

pub fn positive_text(theme: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style { color: Some(colors(theme).positive) }
}

pub fn red_text(theme: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style { color: Some(colors(theme).red.fill) }
}

pub fn gold_text(theme: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style { color: Some(colors(theme).gold.fill) }
}

pub fn on_chrome(theme: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style { color: Some(colors(theme).on_chrome) }
}

pub fn on_chrome_muted(theme: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style { color: Some(alpha(colors(theme).on_chrome, 0.7)) }
}

// ---------- buttons (Button.tsx: primary and alt, solid / outline / ghost) ----------

fn button_base(bg: Option<Color>, text: Color, border_color: Color) -> button::Style {
    button::Style {
        background: bg.map(Background::Color),
        text_color: text,
        border: Border { color: border_color, width: 1.0, radius: RADIUS.into() },
        shadow: Shadow::default(),
        snap: true,
    }
}

fn disabled(mut s: button::Style) -> button::Style {
    s.text_color = alpha(s.text_color, 0.5);
    s.background = s.background.map(|b| match b {
        Background::Color(c) => Background::Color(alpha(c, 0.5)),
        other => other,
    });
    s.border.color = alpha(s.border.color, 0.5);
    s
}

/// The one main action on a screen: accent fill.
pub fn button_primary(theme: &Theme, status: button::Status) -> button::Style {
    let c = colors(theme);
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => mix(c.accent, Color::WHITE, if c.dark { 0.12 } else { 0.1 }),
        _ => c.accent,
    };
    let s = button_base(Some(bg), c.on_accent, bg);
    if status == button::Status::Disabled { disabled(s) } else { s }
}

/// The default secondary button: surface, border.
pub fn button_outline(theme: &Theme, status: button::Status) -> button::Style {
    let c = colors(theme);
    let s = match status {
        button::Status::Hovered | button::Status::Pressed => button_base(Some(c.paper), c.ink, alpha(c.muted, 0.6)),
        _ => button_base(Some(c.surface), c.ink, c.line),
    };
    if status == button::Status::Disabled { disabled(s) } else { s }
}

/// A quiet filled button: paper fill.
pub fn button_solid_alt(theme: &Theme, status: button::Status) -> button::Style {
    let c = colors(theme);
    let s = match status {
        button::Status::Hovered | button::Status::Pressed => button_base(Some(mix(c.paper, c.line, 0.5)), c.ink, alpha(c.muted, 0.6)),
        _ => button_base(Some(c.paper), c.ink, c.line),
    };
    if status == button::Status::Disabled { disabled(s) } else { s }
}

/// No fill until hovered.
pub fn button_ghost(theme: &Theme, status: button::Status) -> button::Style {
    let c = colors(theme);
    let s = match status {
        button::Status::Hovered | button::Status::Pressed => button_base(Some(alpha(c.ink, 0.06)), c.ink, Color::TRANSPARENT),
        _ => button_base(None, c.ink, Color::TRANSPARENT),
    };
    if status == button::Status::Disabled { disabled(s) } else { s }
}

/// Ghost with muted text that turns to ink on hover (icon buttons).
pub fn button_icon(theme: &Theme, status: button::Status) -> button::Style {
    let c = colors(theme);
    match status {
        button::Status::Hovered | button::Status::Pressed => button_base(Some(alpha(c.ink, 0.06)), c.ink, Color::TRANSPARENT),
        button::Status::Disabled => button_base(None, alpha(c.muted, 0.4), Color::TRANSPARENT),
        _ => button_base(None, c.muted, Color::TRANSPARENT),
    }
}

/// A delete action: red text, no fill.
pub fn button_red_ghost(theme: &Theme, status: button::Status) -> button::Style {
    let c = colors(theme);
    let s = match status {
        button::Status::Hovered | button::Status::Pressed => button_base(Some(alpha(c.red.fill, 0.08)), c.red.fill, Color::TRANSPARENT),
        _ => button_base(None, c.red.fill, Color::TRANSPARENT),
    };
    if status == button::Status::Disabled { disabled(s) } else { s }
}

/// A text link (`.link`): accent, no box.
pub fn button_link(theme: &Theme, status: button::Status) -> button::Style {
    let c = colors(theme);
    let text = match status {
        button::Status::Hovered | button::Status::Pressed => mix(c.accent, c.ink, 0.25),
        _ => c.accent,
    };
    button::Style { background: None, text_color: text, border: Border::default(), shadow: Shadow::default(), snap: true }
}

/// A navigation tab in the app bar.
pub fn nav_tab(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let c = colors(theme);
        let text = if active || matches!(status, button::Status::Hovered | button::Status::Pressed) {
            c.on_chrome
        } else {
            alpha(c.on_chrome, 0.7)
        };
        button::Style { background: None, text_color: text, border: Border::default(), shadow: Shadow::default(), snap: true }
    }
}

/// Buttons in the app bar's scan group.
pub fn bar_button(theme: &Theme, status: button::Status) -> button::Style {
    let c = colors(theme);
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => Some(alpha(c.on_chrome, 0.1)),
        _ => None,
    };
    let s = button::Style { background: bg.map(Background::Color), text_color: c.on_chrome, border: Border::default(), shadow: Shadow::default(), snap: true };
    if status == button::Status::Disabled { disabled(s) } else { s }
}

/// Buttons in the page's scan group (ScanButton variant "page").
pub fn page_scan_button(theme: &Theme, status: button::Status) -> button::Style {
    let c = colors(theme);
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => Some(c.paper),
        _ => None,
    };
    let s = button::Style { background: bg.map(Background::Color), text_color: c.ink, border: Border::default(), shadow: Shadow::default(), snap: true };
    if status == button::Status::Disabled { disabled(s) } else { s }
}

/// One option of a segmented control.
pub fn segment(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let c = colors(theme);
        let (bg, text) = if active {
            (Some(c.accent), c.on_accent)
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            (Some(c.paper), c.ink)
        } else {
            (None, c.muted)
        };
        let s = button::Style { background: bg.map(Background::Color), text_color: text, border: Border::default(), shadow: Shadow::default(), snap: true };
        if status == button::Status::Disabled { disabled(s) } else { s }
    }
}

/// A table row: selected rows get an accent tint, hovered rows a faint one.
pub fn table_row(selected: bool, striped: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let c = colors(theme);
        let bg = if selected {
            Some(alpha(c.accent, 0.14))
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            Some(alpha(c.accent, 0.06))
        } else if striped {
            Some(alpha(c.ink, 0.02))
        } else {
            None
        };
        button::Style { background: bg.map(Background::Color), text_color: c.ink, border: Border::default(), shadow: Shadow::default(), snap: true }
    }
}

/// A sortable column header.
pub fn header_button(theme: &Theme, status: button::Status) -> button::Style {
    let c = colors(theme);
    let text = if matches!(status, button::Status::Hovered | button::Status::Pressed) { c.ink } else { c.muted };
    button::Style { background: None, text_color: text, border: Border::default(), shadow: Shadow::default(), snap: true }
}

/// The star of a starred scan (gold) or an unstarred one (muted).
pub fn star_button(starred: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let c = colors(theme);
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let text = if starred { c.gold.fill } else if hovered { c.ink } else { alpha(c.muted, 0.6) };
        let bg = hovered.then(|| Background::Color(alpha(c.ink, 0.06)));
        button::Style { background: bg, text_color: text, border: border::rounded(RADIUS), shadow: Shadow::default(), snap: true }
    }
}

// ---------- inputs ----------

/// `.field`: surface, border, accent ring when focused.
pub fn field(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let c = colors(theme);
    let border_color = match status {
        text_input::Status::Focused { .. } => c.series1,
        text_input::Status::Hovered => alpha(c.muted, 0.6),
        _ => c.line,
    };
    text_input::Style {
        background: Background::Color(if status == text_input::Status::Disabled { c.paper } else { c.surface }),
        border: Border { color: border_color, width: if matches!(status, text_input::Status::Focused { .. }) { 2.0 } else { 1.0 }, radius: RADIUS.into() },
        icon: c.muted,
        placeholder: alpha(c.muted, 0.8),
        value: c.ink,
        selection: alpha(c.series1, 0.35),
    }
}

pub fn select(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let c = colors(theme);
    let border_color = match status {
        pick_list::Status::Opened { .. } => c.series1,
        pick_list::Status::Hovered => alpha(c.muted, 0.6),
        pick_list::Status::Active => c.line,
    };
    pick_list::Style {
        text_color: c.ink,
        placeholder_color: c.muted,
        handle_color: c.muted,
        background: Background::Color(c.surface),
        border: Border { color: border_color, width: 1.0, radius: RADIUS.into() },
    }
}

/// The select in the dark app bar (language).
pub fn bar_select(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let c = colors(theme);
    let hovered = !matches!(status, pick_list::Status::Active);
    pick_list::Style {
        text_color: c.on_chrome,
        placeholder_color: alpha(c.on_chrome, 0.7),
        handle_color: alpha(c.on_chrome, 0.7),
        background: Background::Color(if hovered { alpha(c.on_chrome, 0.1) } else { Color::TRANSPARENT }),
        border: Border { color: alpha(c.on_chrome, 0.3), width: 1.0, radius: RADIUS.into() },
    }
}

pub fn menu(theme: &Theme) -> overlay::menu::Style {
    let c = colors(theme);
    overlay::menu::Style {
        background: Background::Color(c.surface),
        border: Border { color: c.line, width: 1.0, radius: RADIUS.into() },
        text_color: c.ink,
        selected_text_color: c.on_accent,
        selected_background: Background::Color(c.accent),
        shadow: Shadow { color: Color { a: 0.2, ..Color::BLACK }, offset: Vector::new(0.0, 4.0), blur_radius: 12.0 },
    }
}

pub fn check(theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    let c = colors(theme);
    let (checked, hovered, off) = match status {
        checkbox::Status::Active { is_checked } => (is_checked, false, false),
        checkbox::Status::Hovered { is_checked } => (is_checked, true, false),
        checkbox::Status::Disabled { is_checked } => (is_checked, false, true),
    };
    let fill = if checked { c.accent } else { c.surface };
    let s = checkbox::Style {
        background: Background::Color(fill),
        icon_color: c.on_accent,
        border: Border { color: if checked { c.accent } else if hovered { c.muted } else { alpha(c.muted, 0.7) }, width: 1.0, radius: 3.0.into() },
        text_color: Some(c.ink),
    };
    if off { checkbox::Style { background: Background::Color(alpha(fill, 0.5)), ..s } } else { s }
}

pub fn progress(theme: &Theme) -> progress_bar::Style {
    let c = colors(theme);
    progress_bar::Style { background: Background::Color(c.line), bar: Background::Color(c.accent), border: border::rounded(999) }
}

/// Thin scrollbars in the border colour.
pub fn scrollbars(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let c = colors(theme);
    let hovered = matches!(status, scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. });
    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            background: Background::Color(if hovered { c.muted } else { alpha(c.muted, 0.5) }),
            border: border::rounded(4),
        },
    };
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        auto_scroll: scrollable::AutoScroll {
            background: Background::Color(c.surface),
            border: Border { color: c.line, width: 1.0, radius: 999.0.into() },
            shadow: Shadow::default(),
            icon: c.ink,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(c: Color) -> String {
        let b = |x: f32| (x * 255.0).round() as u8;
        format!("#{:02x}{:02x}{:02x}", b(c.r), b(c.g), b(c.b))
    }

    #[test]
    fn oklch_matches_the_browser() {
        // CSS Color 4 reference values.
        assert_eq!(hex(oklch(1.0, 0.0, 0.0)), "#ffffff");
        assert_eq!(hex(oklch(0.0, 0.0, 0.0)), "#000000");
        assert_eq!(hex(oklch(0.627_955_4, 0.257_683_3, 29.233_885)), "#ff0000");
        assert_eq!(hex(oklch(0.519_751_9, 0.176_858_3, 142.495_34)), "#008000");
    }

    #[test]
    fn theme_choice_round_trips_the_stored_value() {
        for c in [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark] {
            assert_eq!(ThemeChoice::from_stored(c.stored()), c);
        }
        assert_eq!(ThemeChoice::from_stored(Some("blue")), ThemeChoice::System);
        assert!(ThemeChoice::System.is_dark(true));
        assert!(!ThemeChoice::Light.is_dark(true));
        assert!(colors(&theme(true)).dark);
        assert!(!colors(&theme(false)).dark);
    }
}
