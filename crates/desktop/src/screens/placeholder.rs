//! The frame Phase 3 screens start from: title, intro, and either the "no data yet" line or what is
//! loaded. Replace with the real screen; keep using `page` / `page_header` for the frame.

use iced::widget::column;
use iced::{Element, Length};

use crate::ctx::Ctx;
use crate::i18n::num;
use crate::theme;
use crate::widgets::{self, page, page_header, panel, rich};

/// `title` and `intro` are message keys; `empty` (a key) is shown when `has_data` is false.
pub fn view<'a, M: Clone + 'static>(ctx: &'a Ctx, title: &str, intro: &str, empty: &str, has_data: bool, body: Option<Element<'a, M>>) -> Element<'a, M> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let intro = (!intro.is_empty()).then(|| widgets::para_muted(tr.t(intro), dir).size(theme::TEXT).into());
    let mut col = column![page_header(tr.t(title), intro, None, dir)].spacing(16).width(Length::Fill);
    if !has_data {
        col = col.push(panel(rich::muted(tr.parts(empty, &[]), vec![], ctx.colors(), theme::SM, dir)).padding([24, 16]));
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
