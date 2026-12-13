//! The website's icons (Lucide, ISC licence), as SVGs tinted by a style function:
//! `icon(Icon::Star, 16.0).style(icons::gold)`.

use std::sync::LazyLock;

use iced::Theme;
use iced::widget::svg::{self, Handle, Svg};

use crate::rtl::Dir;
use crate::theme::{alpha, colors};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Star,
    StarFilled,
    Radar,
    Pencil,
    Trash,
    FolderOpen,
    Alert,
    CircleCheck,
    Download,
    X,
    ArrowUp,
    ArrowDown,
    Settings,
    ChevronDown,
    Check,
    Languages,
    Sun,
    Moon,
    // Shared by the screens (they had their own copies).
    Search,
    Bookmark,
    BookmarkCheck,
    Compare,
    Sliders,
    Columns,
    Target,
    ArrowLeft,
    ArrowRight,
    ChevronLeft,
    ChevronRight,
    Maximize,
    Plus,
    Minus,
    Info,
    Database,
    Flask,
    Spreadsheet,
    RotateCcw,
    Save,
    CircleAlert,
    Undo2,
    Lock,
    LockOpen,
    /// Three dots (a menu of more).
    Ellipsis,
}

const ALL: [Icon; 43] = [
    Icon::Star,
    Icon::StarFilled,
    Icon::Radar,
    Icon::Pencil,
    Icon::Trash,
    Icon::FolderOpen,
    Icon::Alert,
    Icon::CircleCheck,
    Icon::Download,
    Icon::X,
    Icon::ArrowUp,
    Icon::ArrowDown,
    Icon::Settings,
    Icon::ChevronDown,
    Icon::Check,
    Icon::Languages,
    Icon::Sun,
    Icon::Moon,
    Icon::Search,
    Icon::Bookmark,
    Icon::BookmarkCheck,
    Icon::Compare,
    Icon::Sliders,
    Icon::Columns,
    Icon::Target,
    Icon::ArrowLeft,
    Icon::ArrowRight,
    Icon::ChevronLeft,
    Icon::ChevronRight,
    Icon::Maximize,
    Icon::Plus,
    Icon::Minus,
    Icon::Info,
    Icon::Database,
    Icon::Flask,
    Icon::Spreadsheet,
    Icon::RotateCcw,
    Icon::Save,
    Icon::CircleAlert,
    Icon::Undo2,
    Icon::Lock,
    Icon::LockOpen,
    Icon::Ellipsis,
];

const STAR: &str = r#"<path d="M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z"/>"#;

fn body(icon: Icon) -> &'static str {
    match icon {
        Icon::Star | Icon::StarFilled => STAR,
        Icon::Radar => {
            r#"<path d="M19.07 4.93A10 10 0 0 0 6.99 3.34"/><path d="M4 6h.01"/><path d="M2.29 9.62A10 10 0 1 0 21.31 8.35"/><path d="M16.24 7.76A6 6 0 1 0 8.23 16.67"/><path d="M12 18h.01"/><path d="M17.99 11.66A6 6 0 0 1 15.77 16.67"/><circle cx="12" cy="12" r="2"/><path d="m13.41 10.59 5.66-5.66"/>"#
        }
        Icon::Pencil => {
            r#"<path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"/><path d="m15 5 4 4"/>"#
        }
        Icon::Trash => {
            r#"<path d="M10 11v6"/><path d="M14 11v6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M3 6h18"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>"#
        }
        Icon::FolderOpen => {
            r#"<path d="m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2"/>"#
        }
        Icon::Alert => r#"<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4"/><path d="M12 17h.01"/>"#,
        Icon::CircleCheck => r#"<circle cx="12" cy="12" r="10"/><path d="m9 12 2 2 4-4"/>"#,
        Icon::Download => r#"<path d="M12 15V3"/><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m7 10 5 5 5-5"/>"#,
        Icon::X => r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#,
        Icon::ArrowUp => r#"<path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>"#,
        Icon::ArrowDown => r#"<path d="M12 5v14"/><path d="m19 12-7 7-7-7"/>"#,
        Icon::Settings => {
            r#"<path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915"/><circle cx="12" cy="12" r="3"/>"#
        }
        Icon::ChevronDown => r#"<path d="m6 9 6 6 6-6"/>"#,
        Icon::Check => r#"<path d="M20 6 9 17l-5-5"/>"#,
        Icon::Languages => {
            r#"<path d="m5 8 6 6"/><path d="m4 14 6-6 2-3"/><path d="M2 5h12"/><path d="M7 2h1"/><path d="m22 22-5-10-5 10"/><path d="M14 18h6"/>"#
        }
        Icon::Sun => {
            r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>"#
        }
        Icon::Moon => r#"<path d="M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401"/>"#,
        Icon::Search => r#"<circle cx="11" cy="11" r="8"/><path d="m21 21-4.34-4.34"/>"#,
        Icon::Bookmark => r#"<path d="m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16z"/>"#,
        Icon::BookmarkCheck => r#"<path d="m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2Z"/><path d="m9 10 2 2 4-4"/>"#,
        Icon::Compare => {
            r#"<circle cx="5" cy="6" r="3"/><path d="M12 6h5a2 2 0 0 1 2 2v7"/><path d="m15 9-3-3 3-3"/><circle cx="19" cy="18" r="3"/><path d="M12 18H7a2 2 0 0 1-2-2V9"/><path d="m9 15 3 3-3 3"/>"#
        }
        Icon::Sliders => {
            r#"<path d="M21 4h-7"/><path d="M10 4H3"/><path d="M21 12h-9"/><path d="M8 12H3"/><path d="M21 20h-5"/><path d="M12 20H3"/><path d="M14 2v4"/><path d="M8 10v4"/><path d="M16 18v4"/>"#
        }
        Icon::Columns => r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/><path d="M15 3v18"/>"#,
        Icon::Target => r#"<circle cx="12" cy="12" r="10"/><circle cx="12" cy="12" r="6"/><circle cx="12" cy="12" r="2"/>"#,
        Icon::ArrowLeft => r#"<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>"#,
        Icon::ArrowRight => r#"<path d="M5 12h14"/><path d="m12 5 7 7-7 7"/>"#,
        Icon::ChevronLeft => r#"<path d="m15 18-6-6 6-6"/>"#,
        Icon::ChevronRight => r#"<path d="m9 18 6-6-6-6"/>"#,
        Icon::Maximize => r#"<path d="M15 3h6v6"/><path d="M9 21H3v-6"/><path d="M21 3l-7 7"/><path d="M3 21l7-7"/>"#,
        Icon::Plus => r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#,
        Icon::Minus => r#"<path d="M5 12h14"/>"#,
        Icon::Info => r#"<circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/>"#,
        Icon::Database => r#"<ellipse cx="12" cy="5" rx="9" ry="3"/><path d="M3 5V19A9 3 0 0 0 21 19V5"/><path d="M3 12A9 3 0 0 0 21 12"/>"#,
        Icon::Flask => {
            r#"<path d="M14 2v6a2 2 0 0 0 .245.96l5.51 10.08A2 2 0 0 1 18 22H6a2 2 0 0 1-1.755-2.96l5.51-10.08A2 2 0 0 0 10 8V2"/><path d="M6.453 15h11.094"/><path d="M8.5 2h7"/>"#
        }
        Icon::Spreadsheet => {
            r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M8 13h2"/><path d="M14 13h2"/><path d="M8 17h2"/><path d="M14 17h2"/>"#
        }
        Icon::RotateCcw => r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>"#,
        Icon::Save => {
            r#"<path d="M15.2 3a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6 1.4V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/><path d="M17 21v-7a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v7"/><path d="M7 3v4a1 1 0 0 0 1 1h7"/>"#
        }
        Icon::CircleAlert => r#"<circle cx="12" cy="12" r="10"/><line x1="12" x2="12" y1="8" y2="12"/><line x1="12" x2="12.01" y1="16" y2="16"/>"#,
        Icon::Undo2 => r#"<path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5a5.5 5.5 0 0 1-5.5 5.5H11"/>"#,
        Icon::Lock => r#"<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#,
        Icon::LockOpen => r#"<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 9.9-1"/>"#,
        Icon::Ellipsis => r#"<circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/><circle cx="5" cy="12" r="1"/>"#,
    }
}

fn svg_text(icon: Icon) -> String {
    let fill = if icon == Icon::StarFilled { "black" } else { "none" };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="{fill}" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
        body(icon)
    )
}

static HANDLES: LazyLock<Vec<Handle>> = LazyLock::new(|| ALL.iter().map(|&i| Handle::from_memory(svg_text(i).into_bytes())).collect());

/// The icon's SVG, for canvases (`frame.draw_svg`).
pub fn handle(icon: Icon) -> Handle {
    let i = ALL.iter().position(|&x| x == icon).unwrap_or(0);
    HANDLES[i].clone()
}

/// The icon at `size` px, in the text colour until styled.
pub fn icon<'a>(icon: Icon, size: f32) -> Svg<'a> {
    Svg::new(handle(icon)).width(size).height(size).style(ink)
}

/// The icon pointing the reading way: arrows and chevrons are mirrored for right to left, as
/// `rtl:-scale-x-100` does on the website. Other icons are unchanged.
pub fn directed<'a>(icon_: Icon, size: f32, dir: Dir) -> Svg<'a> {
    let i = match (icon_, dir.rtl) {
        (Icon::ArrowLeft, true) => Icon::ArrowRight,
        (Icon::ArrowRight, true) => Icon::ArrowLeft,
        (Icon::ChevronLeft, true) => Icon::ChevronRight,
        (Icon::ChevronRight, true) => Icon::ChevronLeft,
        (i, _) => i,
    };
    icon(i, size)
}

/// "Onward" (the arrow after "Best XI"): right, or left for right to left.
pub fn forward<'a>(size: f32, dir: Dir) -> Svg<'a> {
    directed(Icon::ArrowRight, size, dir)
}

/// The Scout Reporter mark (BrandMark.tsx): a pitch seen from above with one position marked, in
/// its own colours.
pub fn brand_mark<'a>(size: f32) -> Svg<'a> {
    static MARK: LazyLock<Handle> = LazyLock::new(|| {
        let c = crate::theme::oklch(0.5, 0.12, 150.0);
        let b = |x: f32| (x * 255.0).round() as u8;
        let fill = format!("#{:02x}{:02x}{:02x}", b(c.r), b(c.g), b(c.b));
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="2.5" y="1.5" width="19" height="21" rx="2" fill="{fill}"/><g fill="none" stroke="white" stroke-opacity="0.85" stroke-width="1.2"><rect x="2.5" y="1.5" width="19" height="21" rx="2"/><line x1="2.5" y1="12" x2="21.5" y2="12"/><circle cx="12" cy="12" r="3"/><rect x="7.5" y="1.5" width="9" height="4"/><rect x="7.5" y="18.5" width="9" height="4"/></g><circle cx="16" cy="7.5" r="2.1" fill="white"/></svg>"#
        );
        Handle::from_memory(svg.into_bytes())
    });
    Svg::new(MARK.clone()).width(size).height(size).style(|_, _| svg::Style { color: None })
}

fn tint(color: iced::Color) -> svg::Style {
    svg::Style { color: Some(color) }
}

pub fn ink(theme: &Theme, _: svg::Status) -> svg::Style {
    tint(colors(theme).ink)
}

pub fn muted(theme: &Theme, _: svg::Status) -> svg::Style {
    tint(colors(theme).muted)
}

pub fn faint(theme: &Theme, _: svg::Status) -> svg::Style {
    tint(alpha(colors(theme).muted, 0.6))
}

pub fn accent(theme: &Theme, _: svg::Status) -> svg::Style {
    tint(colors(theme).accent)
}

pub fn positive(theme: &Theme, _: svg::Status) -> svg::Style {
    tint(colors(theme).positive)
}

pub fn red(theme: &Theme, _: svg::Status) -> svg::Style {
    tint(colors(theme).red.fill)
}

pub fn gold(theme: &Theme, _: svg::Status) -> svg::Style {
    tint(colors(theme).gold.fill)
}

pub fn on_accent(theme: &Theme, _: svg::Status) -> svg::Style {
    tint(colors(theme).on_accent)
}

pub fn on_chrome(theme: &Theme, _: svg::Status) -> svg::Style {
    tint(colors(theme).on_chrome)
}

/// `text-on-chrome/80`: the header's quiet controls.
pub fn on_chrome_soft(theme: &Theme, _: svg::Status) -> svg::Style {
    tint(alpha(colors(theme).on_chrome, 0.8))
}
