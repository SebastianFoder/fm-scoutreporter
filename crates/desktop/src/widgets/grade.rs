//! GradeStamp.tsx: the letter grade (S++ to F) for a score on FM's 1-20 scale, on its tier's colour
//! with a gradient to the neighbouring hue. (The website's moving fill and shine are not drawn.)

use iced::gradient::Linear;
use iced::widget::{container, row, text};
use iced::{Alignment, Background, Border, Element, Gradient, Length, Radians, Theme};
use scoutreporter_core::grades::{GradeTier, grade_for};

use crate::fonts;
use crate::theme::{self, colors};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StampSize {
    Sm,
    Lg,
}

fn tier_colors(theme: &Theme, tier: GradeTier) -> theme::Grade {
    let c = colors(theme);
    match tier {
        GradeTier::S => c.grade_s,
        GradeTier::A => c.grade_a,
        GradeTier::B => c.grade_b,
        GradeTier::C => c.grade_c,
        GradeTier::D => c.grade_d,
        GradeTier::F => c.grade_f,
    }
}

/// A stamp for a known grade ("A-") of `tier`.
pub fn badge<'a, M: 'a>(grade: &'static str, tier: GradeTier, size: StampSize) -> Element<'a, M> {
    let (w, h, ts, ms) = match size {
        StampSize::Sm => (34.0, 22.0, 14.0, 10.0),
        StampSize::Lg => (52.0, 34.0, 22.0, 14.0),
    };
    let letter = &grade[..1];
    // A typographic minus, as the website shows it.
    let modifier = grade[1..].replace('-', "\u{2212}");
    let ink = move |t: &Theme| text::Style { color: Some(tier_colors(t, tier).ink) };
    let mut content = row![text(letter).size(ts).font(fonts::CONDENSED_HEAVY).style(ink)].align_y(Alignment::Center);
    if !modifier.is_empty() {
        content = content.push(text(modifier).size(ms).font(fonts::CONDENSED_HEAVY).style(ink));
    }
    container(content)
        .width(w)
        .height(h)
        .center_x(Length::Fixed(w))
        .center_y(Length::Fixed(h))
        .style(move |t: &Theme| {
            let g = tier_colors(t, tier);
            let gradient = Linear::new(Radians(std::f32::consts::FRAC_PI_4 * 3.0)).add_stop(0.0, g.fill).add_stop(1.0, g.shift);
            container::Style {
                background: Some(Background::Gradient(Gradient::Linear(gradient))),
                border: Border { radius: 4.0.into(), ..Default::default() },
                text_color: Some(g.ink),
                ..Default::default()
            }
        })
        .into()
}

/// The stamp for a score on the 1-20 scale.
pub fn stamp<'a, M: 'a>(score: f64, size: StampSize) -> Element<'a, M> {
    let g = grade_for(score);
    badge(g.grade, g.tier, size)
}
