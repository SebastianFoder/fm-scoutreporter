//! Rich messages (`t.rich` in next-intl): a message's parts as text spans. `<b>` (and `<strong>`)
//! is semibold; a tag listed in `links` becomes a link that sends its message; any other tag keeps
//! its text plain.
//!
//! ```ignore
//! rich::view(tr.parts("desktop.home.stored.kept", &args), vec![("link", Message::Go(Route::Growth))], ctx.colors(), theme::SMALL, dir)
//! ```

use iced::widget::text::Span;
use iced::widget::{rich_text, span};
use iced::{Color, Element, Font, Length};
use scoutreporter_i18n::Part;

use crate::fonts;
use crate::rtl::Dir;
use crate::theme::Colors;

fn push<M: Clone>(out: &mut Vec<Span<'static, M, Font>>, part: &Part, font: Font, link: Option<&M>, links: &[(&'static str, M)], c: &Colors, base: Color) {
    match part {
        Part::Text(t) => {
            let mut s = span(t.clone()).font(font).color(if link.is_some() { c.accent } else { base });
            if let Some(m) = link {
                s = s.link(m.clone());
            }
            out.push(s);
        }
        Part::Tag(name, children) => {
            let bold = matches!(name.as_str(), "b" | "strong");
            let link = links.iter().find(|(n, _)| n == name).map(|(_, m)| m).or(link);
            let font = if bold || link.is_some() { fonts::SEMIBOLD } else { font };
            for child in children {
                push(out, child, font, link, links, c, base);
            }
        }
    }
}

/// The parts as one paragraph of `size` px in `base` colour, filling the width.
pub fn view_colored<'a, M: Clone + 'static>(parts: Vec<Part>, links: Vec<(&'static str, M)>, c: &Colors, base: Color, size: f32, dir: Dir) -> Element<'a, M> {
    let mut spans = Vec::new();
    for p in &parts {
        push(&mut spans, p, fonts::REGULAR, None, &links, c, base);
    }
    rich_text(spans).on_link_click(|m: M| m).size(size).line_height(crate::theme::LEADING).width(Length::Fill).align_x(dir.text_start()).into()
}

/// In the text colour.
pub fn view<'a, M: Clone + 'static>(parts: Vec<Part>, links: Vec<(&'static str, M)>, c: &Colors, size: f32, dir: Dir) -> Element<'a, M> {
    view_colored(parts, links, c, c.ink, size, dir)
}

/// In the muted colour.
pub fn muted<'a, M: Clone + 'static>(parts: Vec<Part>, links: Vec<(&'static str, M)>, c: &Colors, size: f32, dir: Dir) -> Element<'a, M> {
    view_colored(parts, links, c, c.muted, size, dir)
}
