//! The frame Phase 3 screens start from: title, intro, and either the "no data yet" line or what is
//! loaded. Replace with the real screen; keep using `page` / `page_header` for the frame.
//!
//! Also the "no data yet" box screens show before the first scan ([`no_import`], NoImport in
//! ImportPanel.tsx).

use iced::widget::canvas::{self, Geometry, LineDash, Path, Stroke};
use iced::widget::text::Span;
use iced::widget::{column, container, rich_text, span, stack, text};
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
    // Text runs and key caps side by side in reading order: iced draws span backgrounds where
    // unaligned left-to-right text would be, so a key cap is its own widget.
    let mut items: Vec<Element<'a, M>> = Vec::new();
    let mut spans: Vec<Span<'static, (), Font>> = Vec::new();
    for p in &ctx.tr.parts(key, &[]) {
        push(&mut items, &mut spans, p, None, c);
    }
    flush(&mut items, &mut spans);
    let message = ctx.dir.row(items).spacing(4).align_y(iced::Alignment::Center);
    let body = container(message).padding([40, 24]).center_x(Length::Fill);
    let border = canvas::Canvas::new(Dashed).width(Length::Fill).height(Length::Fill);
    stack![body, border].width(Length::Fill).into()
}

fn flush<'a, M: 'a>(items: &mut Vec<Element<'a, M>>, spans: &mut Vec<Span<'static, (), Font>>) {
    // The row's spacing stands in for the spaces around a key cap.
    if let Some(first) = spans.first_mut() {
        first.text = first.text.trim_start().to_string().into();
    }
    if let Some(last) = spans.last_mut() {
        last.text = last.text.trim_end().to_string().into();
    }
    if !spans.is_empty() {
        items.push(rich_text(std::mem::take(spans)).size(theme::SM).into());
    }
}

/// A message part: plain text muted, `<b>` semibold, `<kbd>` a key cap (`rounded border
/// border-line bg-surface px-1.5 text-[12px] font-semibold text-ink`).
fn push<'a, M: 'a>(items: &mut Vec<Element<'a, M>>, spans: &mut Vec<Span<'static, (), Font>>, part: &Part, tag: Option<&str>, c: &Colors) {
    match part {
        Part::Text(t) if tag == Some("kbd") => {
            flush(items, spans);
            let cap = container(text(t.clone()).size(theme::TINY).font(fonts::SEMIBOLD).style(theme::ink)).padding([0, 6]).style(|t: &Theme| {
                let c = theme::colors(t);
                iced::widget::container::Style { background: Some(c.surface.into()), border: Border { color: c.line, width: 1.0, radius: 4.0.into() }, ..Default::default() }
            });
            items.push(cap.into());
        }
        Part::Text(t) => spans.push(match tag {
            Some("b" | "strong") => span(t.clone()).font(fonts::SEMIBOLD).color(c.ink),
            _ => span(t.clone()).font(fonts::REGULAR).color(c.muted),
        }),
        Part::Tag(name, children) => children.iter().for_each(|p| push(items, spans, p, Some(name.as_str()).or(tag), c)),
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
