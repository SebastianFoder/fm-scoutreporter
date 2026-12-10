//! An attribute value (1 to 20) in its colour band: excellent, good, average or low, by the
//! thresholds of the active attribute colour profile (`core::settings::ColourConfig`, stored under
//! "attributeColorProfiles"). Estimated values (from a scouting range) get a "~" prefix; Phase 3
//! may swap that for the website's EstimatedMark.

use iced::widget::{container, text};
use iced::{Border, Element, Length, Theme};
use scoutreporter_core::settings::{AttributeBand, Thresholds, band_for_value};

use crate::fonts;
use crate::theme::{Band, colors};

fn band_colors(theme: &Theme, band: AttributeBand) -> Band {
    let c = colors(theme);
    match band {
        AttributeBand::Excellent => c.attr_excellent,
        AttributeBand::Good => c.attr_good,
        AttributeBand::Average => c.attr_average,
        AttributeBand::Low => c.attr_low,
    }
}

/// A cell for a band with any text (the colour settings' samples).
pub fn cell_text<'a, M: 'a>(label: String, band: AttributeBand, width: f32, height: f32) -> Element<'a, M> {
    container(text(label).size(13).font(fonts::SEMIBOLD).style(move |t: &Theme| text::Style { color: Some(band_colors(t, band).ink) }))
        .center_x(Length::Fixed(width))
        .center_y(Length::Fixed(height))
        .style(move |t: &Theme| container::Style {
            background: Some(band_colors(t, band).fill.into()),
            border: Border { radius: 3.0.into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// The cell: `value` centred on its band's fill, `width` x `height` px. 0 shows as "-".
pub fn cell<'a, M: 'a>(value: u8, thresholds: &Thresholds, estimated: bool, width: f32, height: f32) -> Element<'a, M> {
    let band = band_for_value(value as f64, thresholds);
    let label = match (value, estimated) {
        (0, _) => "-".to_string(),
        (v, true) => format!("~{v}"),
        (v, false) => v.to_string(),
    };
    container(text(label).size(13).font(fonts::SEMIBOLD).style(move |t: &Theme| text::Style { color: Some(band_colors(t, band).ink) }))
        .center_x(Length::Fixed(width))
        .center_y(Length::Fixed(height))
        .style(move |t: &Theme| container::Style {
            background: Some(band_colors(t, band).fill.into()),
            border: Border { radius: 3.0.into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}
