//! Squad overview (SquadOverview.tsx): the elevens' averages, the squad's size and age, the pitch
//! with each position's health, and the findings grouped into fix, manage and develop.
//!
//! The FM team sheet comparison needs the Picked column of a CSV export, which a scan does not
//! have (the Electron app never shows it either), so it is not drawn here.

use std::collections::HashMap;

use iced::widget::{column, container, text};
use iced::{Alignment, Element, Length};
use scoutreporter_core::best_xi::formations::slot_label;
use scoutreporter_core::squad::analysis::{Finding, FindingKind, ProspectBasis, Severity};

use scoutreporter_i18n::Part;

use super::bits::{self, Tone, chip, spot_badge, tag};
use super::compute::SquadComputed;
use super::{Message, Shown};
use crate::ctx::Ctx;
use crate::icons::Icon;
use crate::i18n::{num, s};
use crate::screens::best_xi::pitch::{Health, HealthEntry, Issue};
use crate::screens::best_xi::ui::{self, delta, fixed, last_name, ltr};
use crate::widgets::{button, hr, panel};
use crate::{fonts, icons, theme};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Fix,
    Manage,
    Develop,
}

impl Group {
    fn of(f: &Finding) -> Group {
        match &f.kind {
            FindingKind::StatusBenched { .. } | FindingKind::StatusStarting { .. } => Group::Manage,
            FindingKind::Prospect { .. } => Group::Develop,
            FindingKind::Ageing { successor: Some(_), .. } => Group::Develop,
            _ => Group::Fix,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Group::Fix => "fix",
            Group::Manage => "manage",
            Group::Develop => "develop",
        }
    }
}

fn rank(s: Severity) -> u8 {
    match s {
        Severity::High => 2,
        Severity::Medium => 1,
        Severity::Info => 0,
    }
}

/// The worst problem at each position (notes do not mark the pitch).
pub fn issues(comp: &SquadComputed) -> HashMap<usize, Severity> {
    let mut out: HashMap<usize, Severity> = HashMap::new();
    let mut mark = |i: usize, s: Severity| {
        if s == Severity::Info {
            return;
        }
        if out.get(&i).is_none_or(|old| rank(s) > rank(*old)) {
            out.insert(i, s);
        }
    };
    for (i, r) in comp.analysis.slots.iter().enumerate() {
        if r.starter.is_none() {
            mark(i, Severity::High);
        }
    }
    for f in &comp.analysis.findings {
        if let Some(i) = f.index
            && !matches!(f.kind, FindingKind::Empty { .. })
        {
            mark(i, f.severity);
        }
    }
    out
}

/// Findings shown with a position in focus (all without one).
pub fn visible(comp: &SquadComputed, focus: Option<usize>) -> Vec<&Finding> {
    let slots = &comp.analysis.slots;
    comp.analysis
        .findings
        .iter()
        .filter(|f| match focus {
            None => true,
            Some(fi) => f.index == Some(fi) || (matches!(f.kind, FindingKind::Empty { .. }) && f.index.is_some_and(|i| slots[i].key == slots[fi].key)),
        })
        .collect()
}

/// `wide`: the window is at least `ui::XL` wide, and the pitch stands beside the notes.
pub fn view<'a>(ctx: &'a Ctx, comp: &'a SquadComputed, shown: Shown, focus: Option<usize>, wide: bool) -> Element<'a, Message> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let a = &comp.analysis;
    let squad = &comp.squad.players;
    let stat = |label: String, items: Vec<Element<'a, Message>>| -> Element<'a, Message> {
        column![text(label).size(theme::TINY).style(theme::muted), dir.row(items).spacing(6).align_y(Alignment::Center)].spacing(2).into()
    };
    let big = |v: Option<f64>| -> Element<'a, Message> { text(v.map_or_else(|| "\u{2013}".to_string(), |x| fixed(tr, x, 2))).size(theme::TEXT).font(fonts::BOLD).into() };

    let mut first: Vec<Element<'a, Message>> = Vec::new();
    if let Some(avg) = a.first_xi.average {
        first.push(ui::stamp_tip(tr, avg, Some(&tr.t("squad.overview.firstXiAverage"))));
    }
    first.push(big(a.first_xi.average));
    if let Some(age) = a.first_xi.average_age {
        first.push(text(tr.f("squad.overview.averageAge", &[("age", s(fixed(tr, age, 1)))])).size(theme::SMALL).style(theme::muted).into());
    }
    let mut second: Vec<Element<'a, Message>> = Vec::new();
    if let Some(avg) = a.second_xi.average {
        second.push(ui::stamp_tip(tr, avg, Some(&tr.t("squad.overview.secondXiAverage"))));
    }
    second.push(big(a.second_xi.average));
    if let (Some(f), Some(sv)) = (a.first_xi.average, a.second_xi.average) {
        second.push(delta(tr, sv - f, 1.0, theme::SMALL));
    }
    if a.second_xi.filled < comp.slots.len() {
        second.push(text(tr.f("squad.overview.unfilled", &[("count", num((comp.slots.len() - a.second_xi.filled) as f64))])).size(theme::SMALL).style(theme::muted).into());
    }
    let unavailable = a.rest.iter().filter(|m| matches!(m.status, scoutreporter_core::squad::analysis::MemberStatus::Loan | scoutreporter_core::squad::analysis::MemberStatus::Injured)).count();
    let average_age = if squad.is_empty() { 0.0 } else { squad.iter().map(|p| p.raw.age as f64).sum::<f64>() / squad.len() as f64 };
    // "<num>72</num><text>players, age 21.2</text>": two items with a gap, as the website's flex row.
    let size_parts = tr.parts("squad.overview.squadSize", &[("count", num(squad.len() as f64)), ("age", s(fixed(tr, average_age, 1))), ("unavailable", num(unavailable as f64))]);
    let size: Vec<Element<'a, Message>> = size_parts
        .iter()
        .map(|p| {
            let (tag, t) = match p {
                Part::Tag(name, children) => (name.as_str(), plain(children)),
                Part::Text(t) => ("", t.clone()),
            };
            if tag == "num" { text(t).size(theme::TEXT).font(fonts::BOLD).into() } else { text(t).size(theme::SMALL).style(theme::muted).into() }
        })
        .collect();
    let stats = dir
        .row([
            stat(tr.t(if comp.potential_basis { "squad.overview.firstXiAtPotential" } else { "squad.overview.firstXi" }), first),
            stat(tr.t("squad.overview.secondXi"), second),
            stat(tr.t("fm.terms.squad"), size),
        ])
        .spacing(28)
        .wrap();

    // The pitch, with the eleven chosen above it.
    let issues = issues(comp);
    let entries = a
        .slots
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let p = if shown == Shown::First { r.starter.as_ref() } else { r.backup.as_ref() };
            let spot = comp.slots[i].spot;
            let issue = issues.get(&i).map(|s| if *s == Severity::High { Issue::High } else { Issue::Medium });
            let name = p.map(|p| comp.name(&p.id).map_or_else(|| tr.t("squad.unknownPlayer"), str::to_string)).unwrap_or_default();
            let title = tr.f(
                "squad.overview.pitchEntry",
                &[
                    ("spot", s(spot.as_str())),
                    ("hasPlayer", s(if p.is_some() { "yes" } else { "no" })),
                    ("name", s(name)),
                    ("score", s(p.map(|p| fixed(tr, p.score, 1)).unwrap_or_default())),
                    ("replacing", s("none")),
                    ("issue", s(issue.map_or("none", |x| if x == Issue::High { "high" } else { "medium" }))),
                ],
            );
            HealthEntry { spot, player: p.map(|p| (last_name(comp.name(&p.id).unwrap_or("")).to_string(), p.score)), issue, injured: false, incoming: false, focused: focus == Some(i), title }
        })
        .collect();
    let health = Health {
        entries,
        nobody: tr.t("squad.nobody"),
        injured_badge: tr.t("squad.overview.injuredBadge"),
        in_badge: tr.t("squad.overview.inBadge"),
        on_click: Box::new(Message::Focus),
    }
    .view(336.0);
    let choice = ui::segmented_fill(
        vec![(Shown::First, tr.t("squad.overview.firstXi"), Some(Message::Shown(Shown::First))), (Shown::Second, tr.t("squad.overview.secondXi"), Some(Message::Shown(Shown::Second)))],
        shown,
        theme::SMALL,
        dir,
    );
    let legend = dir
        .row([
            dir.row([ui::icon(Icon::CircleAlert, 14.0).style(icons::red).into(), text(tr.t("squad.overview.legend.high")).size(theme::TINY).style(theme::muted).into()]).spacing(4).align_y(Alignment::Center).into(),
            dir.row([ui::icon(Icon::Alert, 14.0).style(icons::gold).into(), text(tr.t("squad.overview.legend.medium")).size(theme::TINY).style(theme::muted).into()]).spacing(4).align_y(Alignment::Center).into(),
            text(tr.t("squad.overview.legend.click")).size(theme::TINY).style(theme::muted).into(),
        ])
        .spacing(12)
        .wrap();
    let pitch_col = column![choice, container(health).center_x(Length::Fill), legend].spacing(10).padding(16).width(if wide { Length::Fixed(368.0) } else { Length::Fill });

    // The findings, grouped.
    let shown_findings = visible(comp, focus);
    let mut notes = column![].width(Length::Fill);
    if let Some(fi) = focus {
        let bar = dir
            .row([
                dir.row([spot_badge(comp.slots[fi].spot), text(tr.f("squad.overview.notesAtPosition", &[("count", num(shown_findings.len() as f64))])).size(theme::SMALL).into()])
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Length::Fill)
                    .into(),
                button::link(tr.t("squad.overview.showAll")).on_press(Message::ClearFocus).into(),
            ])
            .align_y(Alignment::Center);
        notes = notes.push(container(bar).padding([8, 16]).width(Length::Fill).style(|t: &iced::Theme| container::Style { background: Some(theme::colors(t).paper.into()), ..Default::default() })).push(hr());
    }
    if a.findings.is_empty() {
        notes = notes.push(container(ui::muted_line(tr.t("squad.overview.nothingToFix"), theme::SM, dir)).padding([24, 16]));
    } else {
        for g in [Group::Fix, Group::Manage, Group::Develop] {
            let items: Vec<&Finding> = shown_findings.iter().copied().filter(|f| Group::of(f) == g).collect();
            if items.is_empty() {
                continue;
            }
            let head = dir
                .row([
                    crate::widgets::section_title(tr.t(&format!("squad.overview.groups.{}.title", g.id()))).into(),
                    text(tr.int(items.len() as f64)).size(theme::SMALL).font(fonts::SEMIBOLD).style(theme::muted).into(),
                    text(tr.t(&format!("squad.overview.groups.{}.blurb", g.id()))).size(theme::TINY).style(theme::muted).into(),
                ])
                .spacing(8)
                .align_y(Alignment::Center);
            let mut group = column![container(head).padding(dir.pad(12.0, 16.0, 4.0, 16.0))].width(Length::Fill);
            for f in items {
                group = group.push(finding_row(ctx, comp, f));
            }
            notes = notes.push(group).push(hr());
        }
    }

    let head = ui::panel_head(tr.t("squad.overview.title"), vec![container(stats).padding([6, 0]).into()], None, dir);
    // From 1280 px wide the pitch stands beside the notes, else above them (xl:grid-cols).
    let body: Element<'a, Message> = if wide {
        dir.row([pitch_col.into(), container(iced::widget::space()).width(1).height(Length::Fill).style(theme::divider).into(), notes.into()]).align_y(Alignment::Start).height(Length::Shrink).into()
    } else {
        column![pitch_col, hr(), notes].into()
    };
    panel(column![head, body]).into()
}

fn finding_row<'a>(ctx: &'a Ctx, comp: &'a SquadComputed, f: &'a Finding) -> Element<'a, Message> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let name = |id: &str| comp.name(id).map_or_else(|| tr.t("squad.unknownPlayer"), str::to_string);
    let age = |id: &str| comp.age(id);
    let pick = |id: &str, score: f64| chip(ctx, &name(id), Some(score), Some(age(id)), false, vec![]);
    let arrow = || -> Element<'a, Message> { ui::arrow(14.0, dir).into() };
    let muted = |t: String| -> Element<'a, Message> { text(t).size(theme::SMALL).style(theme::muted).into() };
    let headline_key = match &f.kind {
        FindingKind::Ageing { successor: Some(_), .. } => "successor",
        k => k.name(),
    };
    let (evidence, advice): (Vec<Element<'a, Message>>, Option<String>) = match &f.kind {
        FindingKind::Empty { count } => {
            let pos = f.index.map(|i| ltr(slot_label(comp.slots[i].slot), dir)).unwrap_or_default();
            (vec![muted(tr.f("squad.findings.empty.evidence", &[("position", s(pos)), ("count", num(*count as f64))]))], Some(tr.t("squad.findings.empty.advice")))
        }
        FindingKind::Weak { starter, gap } => {
            let parts = tr.parts("squad.findings.weak.evidence", &[]);
            // "<delta></delta> on the eleven's average": the delta, then the words.
            let words: String = parts.iter().filter_map(|p| if let scoutreporter_i18n::Part::Text(t) = p { Some(t.as_str()) } else { None }).collect();
            (vec![pick(&starter.id, starter.score), delta(tr, -gap, 1.0, theme::SMALL), muted(words.trim().to_string())], Some(tr.t("squad.findings.weak.advice")))
        }
        FindingKind::NoCover { starter } => (
            vec![pick(&starter.id, starter.score), arrow(), text(tr.t("squad.findings.noCover.evidence")).size(theme::SMALL).font(fonts::SEMIBOLD).style(theme::red_text).into()],
            Some(tr.t("squad.findings.noCover.advice")),
        ),
        FindingKind::DropOff { starter, backup, gap } => (
            vec![pick(&starter.id, starter.score), arrow(), pick(&backup.id, backup.score), delta(tr, -gap, 1.5, theme::SMALL)],
            Some(tr.t("squad.findings.dropOff.advice")),
        ),
        FindingKind::Ageing { starter, age: a, successor } => {
            let mut ev = vec![pick(&starter.id, starter.score)];
            if let Some(sc) = successor {
                ev.push(arrow());
                ev.push(pick(&sc.pick.id, sc.pick.score));
                if let Some(p) = sc.pick.potential {
                    ev.push(muted(tr.f("squad.findings.ageing.atPotential", &[("score", s(fixed(tr, p, 1)))])));
                }
            }
            let key = if successor.is_some() { "squad.findings.ageing.adviceSuccessor" } else { "squad.findings.ageing.adviceNone" };
            (ev, Some(tr.f(key, &[("name", s(name(&starter.id))), ("age", num(*a as f64))])))
        }
        FindingKind::Prospect { starter, prospect, basis } => match basis {
            ProspectBasis::Stars { potential_stars, starter_ability, starter_potential } => (
                vec![
                    chip(ctx, &name(&prospect.pick.id), None, Some(prospect.age), false, vec![]),
                    muted(format!("{} {}\u{2605}", tr.t("fm.terms.potential"), fixed(tr, *potential_stars, 1))),
                    muted(tr.t("squad.findings.prospect.vs")),
                    chip(ctx, &name(&starter.id), None, None, false, vec![]),
                    muted(format!("{} {}\u{2605}", tr.t("squad.ability"), fixed(tr, *starter_ability, 1))),
                ],
                Some(tr.f(
                    "squad.findings.prospect.starsAdvice",
                    &[("starter", s(last_name(&name(&starter.id)))), ("ability", s(fixed(tr, *starter_ability, 1))), ("potential", s(fixed(tr, *starter_potential, 1)))],
                )),
            ),
            ProspectBasis::Attributes { projected, against, starter_at_potential } => (
                vec![
                    chip(ctx, &name(&prospect.pick.id), Some(*projected), Some(prospect.age), false, vec![]),
                    muted(tr.t("squad.findings.prospect.atPotentialVs")),
                    pick(&starter.id, *against),
                ],
                Some(tr.f(
                    "squad.findings.prospect.projectedAdvice",
                    &[("gap", s(fixed(tr, projected - against, 1))), ("starter", s(last_name(&name(&starter.id)))), ("own", s(if *starter_at_potential { "yes" } else { "no" }))],
                )),
            ),
        },
        FindingKind::StatusBenched { id, playing_time, xi } => (
            vec![
                chip(ctx, &name(id), None, Some(age(id)), false, vec![]),
                tag(playing_time.clone(), Tone::Gold),
                muted(tr.t(if *xi == Some(2) { "squad.findings.statusBenched.secondOnly" } else { "squad.findings.statusBenched.neither" })),
            ],
            Some(tr.f("squad.findings.statusBenched.advice", &[("status", s(playing_time.clone()))])),
        ),
        FindingKind::StatusStarting { starter, playing_time } => {
            (vec![pick(&starter.id, starter.score), tag(playing_time.clone(), Tone::Neutral)], Some(tr.t("squad.findings.statusStarting.advice")))
        }
    };
    let mut head: Vec<Element<'a, Message>> = vec![text(tr.t(&format!("squad.findings.headline.{headline_key}"))).size(theme::SM).font(fonts::SEMIBOLD).into()];
    match f.severity {
        Severity::High => head.push(tag(tr.t("squad.findings.severity.high"), Tone::Red)),
        Severity::Medium => head.push(tag(tr.t("squad.findings.severity.medium"), Tone::Gold)),
        Severity::Info => {}
    }
    let mut body = column![dir.row(head).spacing(8).align_y(Alignment::Center), dir.row(evidence).spacing(8).align_y(Alignment::Center).wrap()].spacing(4).width(Length::Fill);
    if let Some(a) = advice {
        body = body.push(ui::muted_line(a, theme::TINY, dir));
    }
    let badge = match f.index {
        Some(i) => spot_badge(comp.slots[i].spot),
        None => bits::badge(tr.t("fm.terms.squad"), true),
    };
    container(dir.row([badge, body.into()]).spacing(12).align_y(Alignment::Start)).padding([10, 16]).width(Length::Fill).into()
}

/// The text of message parts, tags dropped.
fn plain(parts: &[Part]) -> String {
    parts
        .iter()
        .map(|p| match p {
            Part::Text(t) => t.clone(),
            Part::Tag(_, ch) => plain(ch),
        })
        .collect()
}
