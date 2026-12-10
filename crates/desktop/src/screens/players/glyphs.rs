//! The Players screens' own Lucide icons (ISC licence), tinted like `crate::icons`:
//! `glyph(Glyph::Search, 16.0).style(icons::muted)`.

use std::sync::LazyLock;

use iced::widget::svg::{Handle, Svg};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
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
    Info,
    Database,
    Flask,
    Spreadsheet,
}

const ALL: [Glyph; 17] = [
    Glyph::Search,
    Glyph::Bookmark,
    Glyph::BookmarkCheck,
    Glyph::Compare,
    Glyph::Sliders,
    Glyph::Columns,
    Glyph::Target,
    Glyph::ArrowLeft,
    Glyph::ArrowRight,
    Glyph::ChevronLeft,
    Glyph::ChevronRight,
    Glyph::Maximize,
    Glyph::Plus,
    Glyph::Info,
    Glyph::Database,
    Glyph::Flask,
    Glyph::Spreadsheet,
];

fn body(g: Glyph) -> &'static str {
    match g {
        Glyph::Search => r#"<circle cx="11" cy="11" r="8"/><path d="m21 21-4.34-4.34"/>"#,
        Glyph::Bookmark => r#"<path d="m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16z"/>"#,
        Glyph::BookmarkCheck => r#"<path d="m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2Z"/><path d="m9 10 2 2 4-4"/>"#,
        Glyph::Compare => {
            r#"<circle cx="5" cy="6" r="3"/><path d="M12 6h5a2 2 0 0 1 2 2v7"/><path d="m15 9-3-3 3-3"/><circle cx="19" cy="18" r="3"/><path d="M12 18H7a2 2 0 0 1-2-2V9"/><path d="m9 15 3 3-3 3"/>"#
        }
        Glyph::Sliders => {
            r#"<path d="M21 4h-7"/><path d="M10 4H3"/><path d="M21 12h-9"/><path d="M8 12H3"/><path d="M21 20h-5"/><path d="M12 20H3"/><path d="M14 2v4"/><path d="M8 10v4"/><path d="M16 18v4"/>"#
        }
        Glyph::Columns => r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/><path d="M15 3v18"/>"#,
        Glyph::Target => r#"<circle cx="12" cy="12" r="10"/><circle cx="12" cy="12" r="6"/><circle cx="12" cy="12" r="2"/>"#,
        Glyph::ArrowLeft => r#"<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>"#,
        Glyph::ArrowRight => r#"<path d="M5 12h14"/><path d="m12 5 7 7-7 7"/>"#,
        Glyph::ChevronLeft => r#"<path d="m15 18-6-6 6-6"/>"#,
        Glyph::ChevronRight => r#"<path d="m9 18 6-6-6-6"/>"#,
        Glyph::Maximize => r#"<path d="M15 3h6v6"/><path d="M9 21H3v-6"/><path d="M21 3l-7 7"/><path d="M3 21l7-7"/>"#,
        Glyph::Plus => r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#,
        Glyph::Info => r#"<circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/>"#,
        Glyph::Database => r#"<ellipse cx="12" cy="5" rx="9" ry="3"/><path d="M3 5V19A9 3 0 0 0 21 19V5"/><path d="M3 12A9 3 0 0 0 21 12"/>"#,
        Glyph::Flask => {
            r#"<path d="M14 2v6a2 2 0 0 0 .245.96l5.51 10.08A2 2 0 0 1 18 22H6a2 2 0 0 1-1.755-2.96l5.51-10.08A2 2 0 0 0 10 8V2"/><path d="M6.453 15h11.094"/><path d="M8.5 2h7"/>"#
        }
        Glyph::Spreadsheet => {
            r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M8 13h2"/><path d="M14 13h2"/><path d="M8 17h2"/><path d="M14 17h2"/>"#
        }
    }
}

static HANDLES: LazyLock<Vec<Handle>> = LazyLock::new(|| {
    ALL.iter()
        .map(|&g| {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
                body(g)
            );
            Handle::from_memory(svg.into_bytes())
        })
        .collect()
});

/// The glyph at `size` px, in the text colour until styled.
pub fn glyph<'a>(g: Glyph, size: f32) -> Svg<'a> {
    let i = ALL.iter().position(|&x| x == g).unwrap_or(0);
    Svg::new(HANDLES[i].clone()).width(size).height(size).style(crate::icons::ink)
}
