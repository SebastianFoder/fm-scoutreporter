//! The frame Phase 3 screens start from: title, intro, and either the "no data yet" line or what is
//! loaded. Replace with the real screen; keep using `page` / `page_header` for the frame.
//!
//! Also the "no data yet" box screens show before the first scan ([`no_import`], NoImport in
//! ImportPanel.tsx).

use iced::widget::canvas::{self, Geometry, LineDash, Path, Stroke};
use iced::widget::text::Span;
use iced::widget::{column, container, rich_text, span, stack};
use iced::{Border, Element, Font, Length, Point, Rectangle, Renderer, Size, Theme, mouse};
use scoutreporter_i18n::Part;

use crate::ctx::Ctx;
use crate::fonts;
use crate::i18n::num;
use crate::theme::{self, Colors};
use crate::widgets::{self, page, page_header};

/// `title` and `intro` are message keys; `empty` (a key) is shown when `has_data` is false.
pub fn view<'a, M: Clone + 'static>(ctx: &'a Ctx, title: &str, intro: &str, empty: &str, has_data: bool, body: Option<Element<'a, M>>) -> Element<'a, M> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let intro = (!intro.is_empty()).then(|| widgets::para_muted(tr.t(intro), dir).size(theme::TEXT).into());
    let mut col = column![page_header(tr.t(title), intro, None, dir)].spacing(16).width(Length::Fill);
    if !has_data {
        col = col.push(no_import(ctx, empty));
    } else {
        let d = &ctx.data;
        let mut lines = vec![
            tr.f("desktop.counts.players", &[("count", num(d.players.len() as f64))]),
            tr.f("desktop.counts.staff", &[("count", num(d.staff.len() as f64))]),
        ];
        if let Some(sq) = &d.squad {
            lines.push(format!("{}: {}", tr.t("fm.terms.squad"), tr.f("desktop.counts.players", &[("count", num(sq.len() as f64))])));
        }
        // The label in the current language (the datasets keep the one from when they loaded).
        let label = ctx.active_snapshot().map(|s| ctx.scan_label(s)).unwrap_or_else(|| d.players.source.label.clone());
        let summary = format!("{label} · {}", lines.join(" · "));
        col = col.push(widgets::para_muted(summary, dir));
    }
    if let Some(b) = body {
        col = col.push(b);
    }
    page(col, 1280.0)
}

/// The "no data yet" box: the message `key` centred in muted `text-sm` inside a dashed border
/// (`rounded-md border border-dashed px-6 py-10`), `<kbd>` as a key cap and `<b>` in semibold.
pub fn no_import<'a, M: 'a>(ctx: &Ctx, key: &str) -> Element<'a, M> {
    let c = ctx.colors();
    let mut spans: Vec<Span<'static, (), Font>> = Vec::new();
    for p in &ctx.tr.parts(key, &[]) {
        push(&mut spans, p, None, c);
    }
    let message = rich_text(spans).size(theme::SM).width(Length::Fill).align_x(iced::widget::text::Alignment::Center);
    let body = container(message).padding([40, 24]).width(Length::Fill);
    let border = canvas::Canvas::new(Dashed).width(Length::Fill).height(Length::Fill);
    stack![body, border].width(Length::Fill).into()
}

/// Spans of a message part: plain text muted, `<b>` semibold, `<kbd>` a small key cap.
fn push(out: &mut Vec<Span<'static, (), Font>>, part: &Part, tag: Option<&str>, c: &Colors) {
    match part {
        Part::Text(t) => out.push(match tag {
            Some("kbd") => span(format!("\u{a0}{t}\u{a0}"))
                .size(theme::TINY)
                .font(fonts::SEMIBOLD)
                .color(c.ink)
                .background(c.surface)
                .border(Border { color: c.line, width: 1.0, radius: 4.0.into() })
                .padding([0, 2]),
            Some("b" | "strong") => span(t.clone()).font(fonts::SEMIBOLD).color(c.ink),
            _ => span(t.clone()).font(fonts::REGULAR).color(c.muted),
        }),
        Part::Tag(name, children) => children.iter().for_each(|p| push(out, p, Some(name.as_str()).or(tag), c)),
    }
}

/// A 1px dashed rounded border in the line colour over its whole bounds.
struct Dashed;

impl<M> canvas::Program<M> for Dashed {
    type State = ();

    fn draw(&self, _state: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _cursor: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let rect = Path::rounded_rectangle(Point::new(0.5, 0.5), Size::new(bounds.width - 1.0, bounds.height - 1.0), theme::RADIUS.into());
        let stroke = Stroke { line_dash: LineDash { segments: &[3.0, 3.0], offset: 0 }, ..Stroke::default().with_color(theme::colors(theme).line).with_width(1.0) };
        frame.stroke(&rect, stroke);
        vec![frame.into_geometry()]
    }
}
