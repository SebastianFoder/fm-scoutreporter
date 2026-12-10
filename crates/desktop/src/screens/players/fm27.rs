//! A player's FM27 role scores and development plan (Fm27RolePanel.tsx, DevelopmentPlanPanel.tsx).
//! Core builds the plan's text in English; it is worded here in the language from the plan's kinds,
//! variants and numbers. Bars start at the reading start, as the website's (`start-0`).

use iced::widget::canvas::{self, Cache, Geometry, LineDash, Path, Stroke};
use iced::widget::{column, container, space, text};
use iced::{Alignment, Element, Length, Point, Rectangle, Renderer, Size, Theme, mouse};
use scoutreporter_core::Player;
use scoutreporter_core::fm27::benchmarks::{PRIME_BENCHMARK, age_benchmark};
use scoutreporter_core::fm27::development::{AdviceItem, AdviceTone, DevelopmentPlan, FocusKind, TrainingRoleKind, development_plan};
use scoutreporter_core::fm27::player_scores::Fm27PlayerScores;
use scoutreporter_core::fm27::training::CoachingGroupId;
use scoutreporter_core::{AttributeKey, attributes::AttributeKey as K};

use super::{pct, rich_link};
use crate::ctx::Ctx;
use crate::i18n::{num, s};
use crate::icons::{self, Icon};
use crate::rtl::Dir;
use crate::theme::{self, alpha, colors};
use crate::widgets::{self, panel};
use crate::{fonts, i18n::Tr};

/// A horizontal bar on a canvas: a track, an optional outlined bar behind, a solid bar, and
/// vertical marks.
struct Bar {
    /// 0..=1 shares of the width.
    solid: f32,
    outline: Option<f32>,
    /// (share, dashed, width)
    marks: Vec<(f32, bool, f32)>,
    /// Bar height inside the canvas, and the extra room above and below for the marks.
    bar_h: f32,
    pad: f32,
    track_inset: f32,
    radius: f32,
    rtl: bool,
    cache: Cache,
}

impl<M> canvas::Program<M> for Bar {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let c = colors(theme);
        vec![self.cache.draw(renderer, bounds.size(), |frame| {
            let w = bounds.width;
            let top = self.pad;
            let x_of = |share: f32| if self.rtl { w - share * w } else { share * w };
            let bar = |share: f32| {
                let len = (share.clamp(0.0, 1.0) * w).max(0.0);
                let x = if self.rtl { w - len } else { 0.0 };
                (x, len)
            };
            frame.fill(
                &Path::rounded_rectangle(Point::new(0.0, top + self.track_inset), Size::new(w, self.bar_h - 2.0 * self.track_inset), (self.bar_h / 2.0).into()),
                alpha(c.line, 0.7),
            );
            let radii = |r: f32| {
                let mut b = iced::border::Radius::default();
                if self.rtl {
                    b.top_left = r;
                    b.bottom_left = r;
                } else {
                    b.top_right = r;
                    b.bottom_right = r;
                }
                b
            };
            if let Some(o) = self.outline {
                let (x, len) = bar(o);
                let path = Path::rounded_rectangle(Point::new(x + 0.75, top + 0.75), Size::new((len - 1.5).max(0.0), self.bar_h - 1.5), radii(self.radius));
                frame.fill(&path, c.surface);
                frame.stroke(&path, Stroke::default().with_color(c.series1).with_width(1.5));
            }
            let (x, len) = bar(self.solid);
            if len > 0.0 {
                frame.fill(&Path::rounded_rectangle(Point::new(x, top), Size::new(len, self.bar_h), radii(self.radius)), c.series1);
            }
            for &(share, dashed, width) in &self.marks {
                let x = x_of(share.clamp(0.0, 1.0));
                let line = Path::line(Point::new(x, 0.0), Point::new(x, bounds.height));
                let mut stroke = Stroke::default().with_color(if dashed { alpha(c.ink, 0.7) } else { c.ink }).with_width(width);
                if dashed {
                    stroke.line_dash = LineDash { segments: &[3.0, 2.0], offset: 0 };
                }
                frame.stroke(&line, stroke);
            }
        })]
    }
}

/// Role scores are on FM's 1-20 scale; bars start at 0 so lengths stay honest.
fn share20(v: f64) -> f32 {
    (v / 20.0).clamp(0.0, 1.0) as f32
}

fn role_bar<'a, M: 'a>(current: f64, potential: Option<f64>, bench: f64, dir: Dir) -> Element<'a, M> {
    let bar = Bar {
        solid: share20(current),
        outline: potential.filter(|p| *p > current).map(share20),
        marks: vec![(share20(bench), true, 1.0), (share20(PRIME_BENCHMARK), false, 2.0)],
        bar_h: 14.0,
        pad: 4.0,
        track_inset: 5.0,
        radius: 4.0,
        rtl: dir.rtl,
        cache: Cache::new(),
    };
    canvas::Canvas::new(bar).width(Length::Fill).height(22).into()
}

fn share_bar<'a, M: 'a>(tr: &Tr, value: f64, dir: Dir) -> Element<'a, M> {
    let bar = Bar {
        solid: value.clamp(0.0, 1.0) as f32,
        outline: None,
        marks: vec![],
        bar_h: 10.0,
        pad: 0.0,
        track_inset: 3.0,
        radius: 3.0,
        rtl: dir.rtl,
        cache: Cache::new(),
    };
    let label = text(pct(tr, value)).size(theme::SMALL).width(44).align_x(dir.text_end());
    dir.row([canvas::Canvas::new(bar).width(Length::Fill).height(10).into(), label.into()]).spacing(8).align_y(Alignment::Center).into()
}

/// A small legend swatch.
fn swatch<'a, M: 'a>(kind: u8) -> Element<'a, M> {
    container(space())
        .width(if kind >= 2 { 2 } else { 14 })
        .height(if kind >= 2 { 12 } else { 10 })
        .style(move |t: &Theme| {
            let c = colors(t);
            match kind {
                0 => container::Style { background: Some(c.series1.into()), border: iced::border::rounded(2), ..Default::default() },
                1 => container::Style { border: iced::Border { color: c.series1, width: 1.5, radius: 2.0.into() }, ..Default::default() },
                2 => container::Style { background: Some(alpha(c.ink, 0.5).into()), ..Default::default() },
                _ => container::Style { background: Some(c.ink.into()), ..Default::default() },
            }
        })
        .into()
}

/// The FM27 role panel (Fm27RolePanel.tsx).
pub fn role_panel<'a, M: 'a>(ctx: &'a Ctx, scores: &Fm27PlayerScores, age: u16) -> Element<'a, M> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let one = |v: f64| tr.fixed(v, 1);
    let has_potential = scores.best_potential.is_some();
    let bench = age_benchmark(age as f64);
    let rows = scores.roles().iter().map(|r| {
        let best = r.role == scores.best.role;
        let name: Element<'a, M> = text(r.role.as_str())
            .size(theme::SM)
            .font(if best { fonts::BOLD } else { fonts::REGULAR })
            .style(if best { theme::ink } else { theme::muted })
            .width(44)
            .into();
        let mut value = vec![text(one(r.current)).size(theme::SMALL).font(if best { fonts::BOLD } else { fonts::REGULAR }).into()];
        if let Some(p) = r.potential.filter(|_| has_potential) {
            let good = p >= PRIME_BENCHMARK;
            value.push(
                text(format!(" {} {}", dir.forward(), one(p)))
                    .size(theme::SMALL)
                    .font(if good { fonts::SEMIBOLD } else { fonts::REGULAR })
                    .style(if good { theme::positive_text } else { theme::muted })
                    .into(),
            );
        }
        let value: Element<'a, M> = container(dir.row(value)).width(80).align_x(dir.end()).into();
        dir.row([name, role_bar(r.current, r.potential.filter(|_| has_potential), bench, dir), value]).spacing(8).align_y(Alignment::Center).into()
    });
    let mut legend: Vec<Element<'a, M>> = vec![legend_item(swatch(0), tr.t("fm27.roles.now"), dir)];
    if has_potential {
        legend.push(legend_item(swatch(1), tr.t("fm.terms.potential"), dir));
    }
    legend.push(legend_item(swatch(2), tr.f("fm27.roles.ageBenchmark", &[("age", num(age)), ("value", s(one(bench)))]), dir));
    legend.push(legend_item(swatch(3), tr.f("fm27.roles.prime", &[("value", s(one(PRIME_BENCHMARK)))]), dir));
    let stat = |label: String, v: f64| -> Element<'a, M> {
        container(column![
            text(label).size(theme::TINY).style(theme::muted).width(Length::Fill).align_x(dir.text_start()),
            text(pct(tr, v)).size(18).font(fonts::BOLD).style(if v >= 1.0 { theme::positive_text } else { theme::ink }).width(Length::Fill).align_x(dir.text_start()),
        ])
        .padding([8, 12])
        .width(Length::Fill)
        .style(|t: &Theme| container::Style { background: Some(colors(t).surface.into()), ..Default::default() })
        .into()
    };
    let mut stats = vec![stat(tr.t("fm27.roles.vsAge"), scores.vs_age)];
    if let Some(v) = scores.potential_vs_prime {
        stats.push(stat(tr.t("fm27.roles.potentialVsPrime"), v));
    } else {
        stats.push(space().width(Length::Fill).into());
    }
    let stats = container(dir.row(stats).spacing(1)).padding(1).style(|t: &Theme| container::Style {
        background: Some(colors(t).line.into()),
        border: iced::Border { color: colors(t).line, width: 0.0, radius: 4.0.into() },
        ..Default::default()
    });
    let head = dir
        .row([
            widgets::section_title(tr.t("fm27.roles.title")).width(Length::Fill).align_x(dir.text_start()).into(),
            widgets::small(tr.t("fm27.roles.scale")).size(theme::TINY).into(),
        ])
        .align_y(Alignment::Center);
    panel(column![head, column(rows).spacing(6), wrap_row(legend, dir), stats].spacing(12)).padding([14, 16]).into()
}

fn legend_item<'a, M: 'a>(swatch: Element<'a, M>, label: String, dir: Dir) -> Element<'a, M> {
    dir.row([swatch, text(label).size(theme::TINY).style(theme::muted).into()]).spacing(6).align_y(Alignment::Center).into()
}

/// Items in rows that wrap (flex-wrap).
pub fn wrap_row<'a, M: 'a>(items: Vec<Element<'a, M>>, dir: Dir) -> Element<'a, M> {
    iced::widget::Row::with_children(dir.order(items)).spacing(12).align_y(Alignment::Center).wrap().vertical_spacing(6).align_x(dir.start()).into()
}

/// The coach attributes (keys in fm.staffAttributes) that decide how well each group is coached.
fn coach_attributes(id: CoachingGroupId) -> &'static [&'static str] {
    use CoachingGroupId::*;
    match id {
        Fitness => &["fitness"],
        PossessionTechnical => &["possession", "technical"],
        PossessionTactical => &["possession", "tacticalCoaching"],
        AttackingTactical => &["attacking", "tacticalCoaching"],
        DefendingTactical => &["defending", "tacticalCoaching"],
        AttackingTechnical => &["attacking", "technical"],
        DefendingTechnical => &["defending", "technical"],
        SetPieces => &["setPieces"],
        Goalkeeping => &["goalkeeping"],
    }
}

/// The keepers' combined individual focus, as FM names it from its attributes.
const GK_FOCUS: [AttributeKey; 4] = [K::Reflexes, K::Anticipation, K::Positioning, K::Agility];

/// A serde camelCase id ("possessionBallWork").
fn camel_id<T: serde::Serialize>(id: T) -> String {
    serde_json::to_value(id).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

/// An advice item's title and detail in the language (`usePlanText().item`).
fn item_text(tr: &Tr, player: &Player, plan: &DevelopmentPlan, scores: &Fm27PlayerScores, it: &AdviceItem) -> (String, String) {
    let one = |v: f64| tr.fixed(v, 1);
    let raw = &player.raw;
    let gap = plan.ca_gap.unwrap_or(0) as f64;
    let ca = raw.current_ability.unwrap_or(0) as f64;
    let pa = raw.potential_ability.unwrap_or(0) as f64;
    let value = raw.professionalism.unwrap_or(0) as f64;
    let professionalism = tr.t("fm.attributes.professionalism");
    let t = |k: &str| tr.t(&format!("fm27.plan.items.{k}"));
    let f = |k: &str, args: &[(&str, scoutreporter_i18n::Arg)]| tr.f(&format!("fm27.plan.items.{k}"), args);
    match it.variant {
        "role" => match scores.best_potential {
            Some(bp) => (
                f("role.title", &[("role", s(bp.role.as_str()))]),
                f(
                    "role.detail",
                    &[
                        ("bestRole", s(scores.best.role.as_str())),
                        ("bestScore", s(one(scores.best.score))),
                        ("potentialRole", s(bp.role.as_str())),
                        ("potentialScore", s(one(bp.score))),
                    ],
                ),
            ),
            None => (it.title.clone(), it.detail.clone()),
        },
        "gapClose" => (t("gapClose.title"), f("gapClose.detail", &[("gap", num(gap)), ("ca", num(ca)), ("pa", num(pa))])),
        "gapUnlikely" => (t("gapUnlikely.title"), f("gapUnlikely.detail", &[("gap", num(gap)), ("age", num(raw.age)), ("endAge", num(plan.end_age))])),
        "gapLeft" => (
            f("gapLeft.title", &[("gap", num(gap))]),
            f(
                "gapLeft.detail",
                &[
                    ("ca", num(ca)),
                    ("pa", num(pa)),
                    ("seasons", num(plan.seasons_left)),
                    ("endAge", num(plan.end_age)),
                    ("goalkeeper", s(if plan.is_goalkeeper { "yes" } else { "no" })),
                ],
            ),
        ),
        "minutesPeak" => (t("minutesPeak.title"), t("minutesPeak.detail")),
        "minutesSenior" => (t("minutesSenior.title"), t("minutesSenior.detail")),
        "minutesPast" => (t("minutesPast.title"), f("minutesPast.detail", &[("endAge", num(plan.end_age))])),
        "profHigh" => (f("profHigh.title", &[("attribute", s(professionalism)), ("value", num(value))]), t("profHigh.detail")),
        "profLow" => (
            f("profLow.title", &[("attribute", s(professionalism)), ("value", num(value)), ("level", s(if value < 10.0 { "low" } else { "average" }))]),
            t("profLow.detail"),
        ),
        "det" => (
            f("det.title", &[("attribute", s(tr.attribute(K::Determination))), ("value", num(raw.attrs[K::Determination]))]),
            t("det.detail"),
        ),
        "schedule" => (t("schedule.title"), t("schedule.detail")),
        // A note core added later that nothing here translates yet: its English.
        _ => (it.title.clone(), it.detail.clone()),
    }
}

fn line<'a, M: 'a>(left: Element<'a, M>, right: String, dir: Dir) -> Element<'a, M> {
    dir.row([container(left).width(Length::Fill).align_x(dir.start()).into(), text(right).size(theme::TINY).style(theme::muted).wrapping(text::Wrapping::None).into()])
        .spacing(12)
        .align_y(Alignment::Center)
        .into()
}

/// The development plan (DevelopmentPlanPanel.tsx). `two_columns` on a wide layout.
pub fn development_panel<'a, M: Clone + 'static>(ctx: &'a Ctx, player: &Player, scores: &Fm27PlayerScores, two_columns: bool, on_link: impl Fn(String) -> M) -> Element<'a, M> {
    let tr = &ctx.tr;
    let dir = ctx.dir;
    let plan = development_plan(player);
    let raw = &player.raw;
    let one = |v: f64| tr.fixed(v, 1);
    let role = plan.role.role.as_str();
    let p = |k: &str| tr.t(&format!("fm27.plan.{k}"));

    let (focus_name, focus_reason) = match plan.focus.kind {
        FocusKind::Goalkeeper => (GK_FOCUS.map(|k| tr.attribute(k)).join(" / "), p("focus.goalkeeperReason")),
        FocusKind::Quickness => (
            p("focus.quickness"),
            tr.f("fm27.plan.focus.quicknessReason", &[("pace", num(raw.attrs[K::Pace])), ("acceleration", num(raw.attrs[K::Acceleration]))]),
        ),
        FocusKind::Attribute => match plan.focus.attribute {
            Some(k) => {
                let attribute = tr.attribute(k);
                (
                    attribute.clone(),
                    tr.f(
                        "fm27.plan.focus.attributeReason",
                        &[("pace", num(raw.attrs[K::Pace])), ("acceleration", num(raw.attrs[K::Acceleration])), ("attribute", s(attribute)), ("role", s(role))],
                    ),
                )
            }
            None => (plan.focus.name.clone(), plan.focus.reason.clone()),
        },
        FocusKind::QuicknessFallback => (p("focus.quickness"), p("focus.quicknessFallbackReason")),
    };
    let (training_name, training_reason) = match plan.training_role.kind {
        TrainingRoleKind::None => (p("trainingRole.goalkeeper"), p("trainingRole.goalkeeperReason")),
        kind => (tr.f("fm27.plan.trainingRole.outfield", &[("role", s(camel_id(kind)))]), p("trainingRole.outfieldReason")),
    };
    let fact = |label: String, name: String, reason: String| -> Element<'a, M> {
        column![
            widgets::para_muted(label, dir).size(theme::TINY),
            widgets::para(name, dir).font(fonts::SEMIBOLD),
            widgets::para_muted(reason, dir),
        ]
        .spacing(2)
        .into()
    };
    let sub_title = |s: String| -> Element<'a, M> { widgets::para(s, dir).size(theme::SMALL).font(fonts::SEMIBOLD).into() };

    let mut sessions: Vec<Element<'a, M>> = vec![sub_title(tr.f("fm27.plan.sessions.title", &[("role", s(role))]))];
    match &plan.sessions {
        Some(list) => {
            let items = list.iter().map(|ses| {
                let label = tr.t(&format!("fm.trainingSchedules.{}", camel_id(ses.id)));
                let builds = if ses.builds.is_empty() {
                    p("sessions.nothingExtra")
                } else {
                    tr.f("fm27.plan.sessions.more", &[("attributes", s(ses.builds.iter().map(|k| tr.attribute(*k)).collect::<Vec<_>>().join(", ")))])
                };
                column![line(text(label).size(theme::SM).font(fonts::SEMIBOLD).into(), builds, dir), share_bar(tr, ses.relative, dir)].spacing(2).into()
            });
            sessions.push(column(items).spacing(8).into());
            sessions.push(widgets::para_muted(p("sessions.note"), dir).size(theme::TINY).into());
        }
        None => sessions.push(widgets::para_muted(p("sessions.goalkeeper"), dir).into()),
    }

    let left = column![
        fact(p("focusLabel"), focus_name, focus_reason),
        fact(p("trainingRoleLabel"), training_name, training_reason),
        column(sessions).spacing(8),
    ]
    .spacing(14)
    .width(Length::Fill);

    let mut right: Vec<Element<'a, M>> = Vec::new();
    if !plan.coaching.is_empty() {
        let items = plan.coaching.iter().map(|c| {
            let label = tr.t(&format!("fm.coachingGroups.{}", camel_id(c.group.id)));
            let names: Vec<String> = coach_attributes(c.group.id).iter().map(|k| tr.t(&format!("fm.staffAttributes.{k}"))).collect();
            let coach = tr.f("fm27.plan.coaching.coach", &[("attributes", s(tr.list(&names)))]);
            column![line(text(label).size(theme::SM).font(fonts::SEMIBOLD).into(), coach, dir), share_bar(tr, c.share, dir)].spacing(2).into()
        });
        right.push(
            column![
                sub_title(p("coaching.title")),
                widgets::para_muted(tr.f("fm27.plan.coaching.subtitle", &[("role", s(role))]), dir).size(theme::TINY),
                column(items).spacing(8),
            ]
            .spacing(4)
            .into(),
        );
    }
    let notes = plan.items.iter().map(|it| {
        let (title, detail) = item_text(tr, player, &plan, scores, it);
        let (icon, style): (Element<'a, M>, fn(&Theme) -> text::Style) = match it.tone {
            AdviceTone::Positive => (icons::icon(Icon::CircleCheck, 16.0).style(icons::positive).into(), theme::positive_text),
            AdviceTone::Info => (super::glyphs::glyph(super::glyphs::Glyph::Info, 16.0).style(icons::muted).into(), theme::ink),
            AdviceTone::Warning => (icons::icon(Icon::Alert, 16.0).style(icons::ink).into(), theme::ink),
        };
        dir.row([
            container(icon).padding(iced::Padding { top: 2.0, ..Default::default() }).into(),
            column![widgets::para(title, dir).font(fonts::SEMIBOLD).style(style), widgets::para_muted(detail, dir)].spacing(2).into(),
        ])
        .spacing(10)
        .align_y(Alignment::Start)
        .into()
    });
    right.push(column(notes).spacing(12).into());
    let right = column(right).spacing(14).width(Length::Fill);

    let body: Element<'a, M> = if two_columns { dir.row([left.into(), right.into()]).spacing(32).into() } else { column![left, right].spacing(20).into() };

    let built_for = tr.f(
        "fm27.plan.builtFor",
        &[("atPa", s(if player.potential.is_some() { "yes" } else { "no" })), ("role", s(role)), ("score", s(one(plan.role.score)))],
    );
    let head = dir
        .row([
            widgets::section_title(p("title")).width(Length::Fill).align_x(dir.text_start()).into(),
            widgets::small(built_for).size(theme::TINY).into(),
        ])
        .spacing(12)
        .align_y(Alignment::Center);
    let mut tail = vec![scoutreporter_i18n::Part::Text(" ".into())];
    if raw.age > plan.end_age {
        tail.push(scoutreporter_i18n::Part::Text(format!("{} ", p("younger"))));
    }
    tail.push(scoutreporter_i18n::Part::Text(p("odds")));
    let mut parts = tr.parts("fm27.plan.source", &[]);
    parts.extend(tail);
    let source = rich_link(ctx, parts, on_link("https://github.com/jamiebolden/fm-scoring".into()), theme::TINY);
    let foot = column![widgets::hr(), source].spacing(10);
    panel(column![head, body, foot].spacing(14)).padding([16, 16]).into()
}
