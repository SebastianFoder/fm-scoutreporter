//! Small flags for the language picker (port of packages/ui/components/Flag.tsx): drawn as SVG in
//! a 30 x 20 box, shown 20 x 14 px with the sides cut (`preserveAspectRatio="xMidYMid slice"`),
//! 2px corners and a faint dark ring, as on the website.

use std::fmt::Write as _;
use std::sync::LazyLock;

use iced::widget::svg::{self, Handle, Svg};
use scoutreporter_i18n::locales::FlagCode;

const W: f32 = 30.0;
const H: f32 = 20.0;
/// Shown size (`h-3.5 w-5`).
pub const WIDTH: f32 = 20.0;
pub const HEIGHT: f32 = 14.0;

const ALL: [FlagCode; 20] = [
    FlagCode::Gb,
    FlagCode::Fr,
    FlagCode::De,
    FlagCode::Es,
    FlagCode::Mx,
    FlagCode::Pt,
    FlagCode::It,
    FlagCode::Nl,
    FlagCode::Dk,
    FlagCode::Se,
    FlagCode::No,
    FlagCode::Pl,
    FlagCode::Tr,
    FlagCode::Gr,
    FlagCode::Ru,
    FlagCode::Sa,
    FlagCode::Id,
    FlagCode::Jp,
    FlagCode::Kr,
    FlagCode::Cn,
];

fn rect(x: f32, y: f32, w: f32, h: f32, fill: &str) -> String {
    format!(r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{fill}"/>"#)
}

fn field(fill: &str) -> String {
    rect(0.0, 0.0, W, H, fill)
}

/// A Nordic cross: the upright sits left of centre.
fn nordic(f: &str, cross: &str, inner: Option<&str>) -> String {
    let mut s = field(f) + &rect(8.0, 0.0, 6.0, H, cross) + &rect(0.0, 7.0, W, 6.0, cross);
    if let Some(i) = inner {
        s += &(rect(9.5, 0.0, 3.0, H, i) + &rect(0.0, 8.5, W, 3.0, i));
    }
    s
}

fn vertical(a: &str, b: &str, c: &str) -> String {
    rect(0.0, 0.0, 10.0, H, a) + &rect(10.0, 0.0, 10.0, H, b) + &rect(20.0, 0.0, 10.0, H, c)
}

fn horizontal(a: &str, b: &str, c: &str) -> String {
    rect(0.0, 0.0, W, 7.0, a) + &rect(0.0, 6.67, W, 6.67, b) + &rect(0.0, 13.33, W, 6.67, c)
}

/// A five-pointed star of radius `r`, turned `angle` degrees.
fn star(cx: f32, cy: f32, r: f32, angle: f32, fill: &str) -> String {
    let mut points = String::new();
    for i in 0..10 {
        let a = ((i as f32 * 36.0 - 90.0) * std::f32::consts::PI) / 180.0;
        let d = if i % 2 == 0 { r } else { r * 0.382 };
        let _ = write!(points, "{}{:.2},{:.2}", if i > 0 { " " } else { "" }, cx + d * a.cos(), cy + d * a.sin());
    }
    let turn = if angle != 0.0 { format!(r#" transform="rotate({angle} {cx} {cy})""#) } else { String::new() };
    format!(r#"<polygon points="{points}" fill="{fill}"{turn}/>"#)
}

/// One trigram of the Korean flag: three bars, `broken` ones split in the middle.
fn trigram(cx: f32, cy: f32, angle: f32, broken: [bool; 3]) -> String {
    let mut s = format!(r##"<g transform="rotate({angle} {cx} {cy})" fill="#000">"##);
    for (i, split) in broken.iter().enumerate() {
        let y = cy - 2.0 + i as f32 * 1.6;
        if *split {
            let _ = write!(s, r#"<rect x="{}" y="{y}" width="2.1" height="1"/><rect x="{}" y="{y}" width="2.1" height="1"/>"#, cx - 2.5, cx + 0.4);
        } else {
            let _ = write!(s, r#"<rect x="{}" y="{y}" width="5" height="1"/>"#, cx - 2.5);
        }
    }
    s + "</g>"
}

fn body(code: FlagCode) -> String {
    match code {
        FlagCode::Gb => field("#012169")
            + r##"<path d="M0 0L30 20M30 0L0 20" stroke="#fff" stroke-width="4"/><path d="M0 0L30 20M30 0L0 20" stroke="#C8102E" stroke-width="1.6"/><path d="M15 0V20M0 10H30" stroke="#fff" stroke-width="6"/><path d="M15 0V20M0 10H30" stroke="#C8102E" stroke-width="3.4"/>"##,
        FlagCode::Fr => vertical("#0055A4", "#fff", "#EF4135"),
        FlagCode::It => vertical("#009246", "#fff", "#CE2B37"),
        FlagCode::De => horizontal("#000", "#DD0000", "#FFCE00"),
        FlagCode::Es => field("#AA151B") + &rect(0.0, 5.0, W, 10.0, "#F1BF00"),
        FlagCode::Dk => nordic("#C8102E", "#fff", None),
        FlagCode::Se => nordic("#006AA7", "#FECC02", None),
        FlagCode::No => nordic("#BA0C2F", "#fff", Some("#00205B")),
        FlagCode::Kr => {
            field("#fff")
                + r##"<circle cx="15" cy="10" r="5" fill="#003478"/><path d="M10 10A5 5 0 0 1 20 10A2.5 2.5 0 0 1 15 10A2.5 2.5 0 0 0 10 10Z" fill="#C60C30" transform="rotate(33.7 15 10)"/>"##
                + &trigram(6.0, 4.5, -56.3, [false, false, false])
                + &trigram(24.0, 15.5, -56.3, [true, true, true])
                + &trigram(24.0, 4.5, 56.3, [false, true, false])
                + &trigram(6.0, 15.5, 56.3, [true, false, true])
        }
        FlagCode::Cn => {
            let y = "#FFDE00";
            field("#EE1C25") + &star(5.0, 5.0, 3.0, 0.0, y) + &star(10.0, 2.0, 1.0, 23.0, y) + &star(12.0, 4.0, 1.0, 45.9, y) + &star(12.0, 7.0, 1.0, 69.9, y) + &star(10.0, 9.0, 1.0, 20.7, y)
        }
        // The eagle on its cactus, reduced to a brown dot over a green arc.
        FlagCode::Mx => {
            vertical("#006847", "#fff", "#CE1126")
                + r##"<path d="M12.6 11.2A2.6 2.6 0 0 0 17.4 11.2" fill="none" stroke="#006847" stroke-width="0.9"/><circle cx="15" cy="9.6" r="1.9" fill="#8C5A2B"/>"##
        }
        // The armillary sphere and shield, simplified.
        FlagCode::Pt => {
            field("#DA291C")
                + &rect(0.0, 0.0, 12.0, H, "#046A38")
                + r##"<circle cx="12" cy="10" r="3.6" fill="#FFE900"/><rect x="10.7" y="8.4" width="2.6" height="3.2" rx="0.6" fill="#DA291C"/>"##
                + &rect(11.5, 9.2, 1.0, 1.6, "#fff")
        }
        FlagCode::Nl => horizontal("#AE1C28", "#fff", "#21468B"),
        FlagCode::Pl => field("#fff") + &rect(0.0, 10.0, W, 10.0, "#DC143C"),
        FlagCode::Tr => field("#E30A17") + r##"<circle cx="11" cy="10" r="5" fill="#fff"/><circle cx="12.25" cy="10" r="4" fill="#E30A17"/>"## + &star(16.6, 10.0, 2.2, -90.0, "#fff"),
        FlagCode::Gr => {
            let mut s = String::new();
            for i in 0..9 {
                s += &rect(0.0, i as f32 * H / 9.0, W, H / 9.0 + 0.05, if i % 2 == 0 { "#0D5EAF" } else { "#fff" });
            }
            s + &rect(0.0, 0.0, H * 5.0 / 9.0, H * 5.0 / 9.0, "#0D5EAF") + &rect(0.0, H * 2.0 / 9.0, H * 5.0 / 9.0, H / 9.0, "#fff") + &rect(H * 2.0 / 9.0, 0.0, H / 9.0, H * 5.0 / 9.0, "#fff")
        }
        FlagCode::Ru => horizontal("#fff", "#0039A6", "#D52B1E"),
        // The shahada as a wavy line, and the sword below it.
        FlagCode::Sa => {
            field("#006C35")
                + r##"<path d="M8 8.5Q10 6.5 12 8.5T16 8.5T20 8.5T22.5 7.5" fill="none" stroke="#fff" stroke-width="1.3" stroke-linecap="round"/>"##
                + &rect(8.0, 13.0, 13.5, 0.9, "#fff")
                + &rect(20.5, 12.2, 0.9, 2.5, "#fff")
        }
        FlagCode::Id => field("#fff") + &rect(0.0, 0.0, W, 10.0, "#CE1126"),
        FlagCode::Jp => field("#fff") + r##"<circle cx="15" cy="10" r="6" fill="#BC002D"/>"##,
    }
}

/// The whole SVG: the 30 x 20 flag cut to the 20 x 14 box (as `slice`), rounded, with the ring.
fn svg_text(code: FlagCode) -> String {
    // The box's aspect in flag units: 20 units high, so 20 * 20 / 14 wide, centred.
    let vw = H * WIDTH / HEIGHT;
    let vx = (W - vw) / 2.0;
    // 1px and 2px in flag units.
    let px = H / HEIGHT;
    let r = 2.0 * px;
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" viewBox="{vx} 0 {vw} {H}"><defs><clipPath id="c"><rect x="{vx}" y="0" width="{vw}" height="{H}" rx="{r}"/></clipPath></defs><g clip-path="url(#c)">{}</g><rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="none" stroke="rgba(0,0,0,0.15)" stroke-width="{px}"/></svg>"#,
        body(code),
        vx + px / 2.0,
        px / 2.0,
        vw - px,
        H - px,
        r - px / 2.0,
    )
}

static HANDLES: LazyLock<Vec<Handle>> = LazyLock::new(|| ALL.iter().map(|&c| Handle::from_memory(svg_text(c).into_bytes())).collect());

/// The flag, 20 x 14 px, in its own colours.
pub fn flag<'a>(code: FlagCode) -> Svg<'a> {
    let i = ALL.iter().position(|&c| c == code).unwrap_or(0);
    Svg::new(HANDLES[i].clone()).width(WIDTH).height(HEIGHT).style(|_, _| svg::Style { color: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_flag_is_drawn() {
        for code in ALL {
            let s = svg_text(code);
            assert!(s.starts_with("<svg") && s.ends_with("</svg>"));
            assert!(s.len() > 300, "{code:?} has a body");
        }
    }
}
