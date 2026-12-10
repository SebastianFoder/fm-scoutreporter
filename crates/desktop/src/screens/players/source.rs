//! The source bar above the results (SourceBar.tsx): what is loaded (sample scan, FM search, whole
//! save or part of it), how many players, when it was scanned, the career shortlists are kept
//! under, and a way to change the scan.

use iced::widget::{container, text};
use iced::{Alignment, Element, Length};
use scoutreporter_core::scouting::dataset::{DatasetInfo, DatasetKind};

use super::fm27::wrap_row;
use super::glyphs::{Glyph, glyph};
use crate::ctx::Ctx;
use crate::fonts;
use crate::i18n::{num, s};
use crate::icons::{self, Icon};
use crate::theme;
use crate::widgets::button::{self, Size};
use crate::widgets::{self, panel};

/// "sample", "scanSubset", ...: the kind's key in the messages.
pub fn kind_key(kind: DatasetKind) -> &'static str {
    match kind {
        DatasetKind::Sample => "sample",
        DatasetKind::Csv => "csv",
        DatasetKind::ScanSample => "scanSample",
        DatasetKind::ScanSearch => "scanSearch",
        DatasetKind::ScanClub => "scanClub",
        DatasetKind::ScanFull => "scanFull",
        DatasetKind::ScanSubset => "scanSubset",
        DatasetKind::Unknown => "unknown",
    }
}

fn is_scan(kind: DatasetKind) -> bool {
    kind_key(kind).starts_with("scan")
}

/// What the list searches, for the result count ("in the loaded part of the scan only").
pub fn scope_note(ctx: &Ctx, d: &DatasetInfo) -> String {
    ctx.tr.t(&format!("scouting.source.scope.{}", kind_key(d.kind)))
}

pub fn view<'a, M: Clone + 'static>(ctx: &'a Ctx, d: &DatasetInfo, change_scan: M) -> Element<'a, M> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let t = |k: &str| tr.t(&format!("scouting.source.{k}"));
    let kind_icon: Element<'a, M> = match d.kind {
        DatasetKind::Sample | DatasetKind::ScanSample => glyph(Glyph::Flask, 16.0).style(icons::muted).into(),
        k if is_scan(k) => icons::icon(Icon::Radar, 16.0).style(icons::muted).into(),
        _ => glyph(Glyph::Spreadsheet, 16.0).style(icons::muted).into(),
    };
    let n = |v: u64| s(tr.int(v as f64));
    let coverage = match (d.kind, d.total) {
        (DatasetKind::ScanSubset, Some(total)) => tr.f("scouting.source.coverage.subset", &[("loaded", n(d.loaded)), ("total", n(total))]),
        (DatasetKind::ScanSearch, _) => tr.f("scouting.source.coverage.search", &[("loaded", n(d.loaded)), ("search", num(d.search.unwrap_or(d.loaded) as f64))]),
        _ => tr.f("scouting.source.coverage.all", &[("loaded", n(d.loaded))]),
    };
    let kind_label = t(&format!("kind.{}", kind_key(d.kind)));
    // The stored scan's name in the language now (the loaded label keeps the language it loaded in).
    let label = ctx.data.snapshot_id.as_deref().and_then(|id| ctx.snapshots.iter().find(|s| s.id == id)).map(|s| ctx.scan_label(s)).unwrap_or_else(|| d.label.clone());
    // The sample scan's label is its kind's name: shown once.
    let sample_name = d.kind == DatasetKind::ScanSample && label == tr.t("desktop.scanLabel.sample");
    let show_label = !label.is_empty() && d.kind != DatasetKind::Sample && label != kind_label && !sample_name;
    let mut items: Vec<Element<'a, M>> = vec![dir.row([kind_icon, text(kind_label).size(theme::SM).font(fonts::SEMIBOLD).into()]).spacing(6).align_y(Alignment::Center).into()];
    if show_label {
        items.push(widgets::small(label).size(theme::SM).into());
    }
    items.push(
        dir.row([glyph(Glyph::Database, 14.0).style(icons::muted).into(), widgets::small(coverage).size(theme::SM).into()])
            .spacing(4)
            .align_y(Alignment::Center)
            .into(),
    );
    if let Some(at) = d.taken_at.as_deref().filter(|a| !a.is_empty()) {
        let key = if is_scan(d.kind) { "scouting.source.scanned" } else { "scouting.source.imported" };
        items.push(widgets::small(tr.f(key, &[("when", s(tr.short_date_time(at)))])).into());
    }
    if is_scan(d.kind) && d.kind != DatasetKind::ScanSample && !d.scope_label.is_empty() {
        let career = widgets::rich::muted(tr.parts("scouting.source.career", &[("name", s(d.scope_label.clone()))]), vec![], ctx.colors(), theme::SMALL, dir);
        items.push(widgets::tip(container(career).width(Length::Shrink), t("careerTitle"), iced::widget::tooltip::Position::Bottom));
    }
    if d.unverified {
        items.push(
            dir.row([icons::icon(Icon::Alert, 14.0).style(icons::red).into(), text(t("unverified")).size(theme::SMALL).font(fonts::SEMIBOLD).style(theme::red_text).into()])
                .spacing(4)
                .align_y(Alignment::Center)
                .into(),
        );
    }
    let change = button::outline(t("changeScan"), Size::Sm).on_press(change_scan);
    let bar = dir.row([container(wrap_row(items, dir)).width(Length::Fill).into(), change.into()]).spacing(12).align_y(Alignment::Center);
    panel(bar).padding([8, 16]).into()
}
