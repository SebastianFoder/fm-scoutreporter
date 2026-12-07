//! Line-up slot settings and the profile each slot is scored on (port of best-xi/roles.ts).

use crate::best_xi::formations::{FormationSpot, default_slot_role, is_valid_formation, sort_spots, spots_for_slots};
use crate::position_slots::PositionSlot;
use crate::scoring::LEGACY_EMPHASIS;
use crate::weights::{AttributeWeights, WeightEmphasis, WeightProfile};
use serde::{Deserialize, Serialize};

/// Role value meaning "the FM27 benchmark role for this position".
pub const AUTO: &str = "auto";

/// One position of a line-up: its spot on the tactics pitch, the export position that spot needs
/// (kept in step with the spot), and the weight profile it is scored on (a profile id, or [`AUTO`]).
/// Stored as `{ spot, slot, role }`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotSetting {
    pub spot: FormationSpot,
    pub slot: PositionSlot,
    pub role: String,
}

pub fn slot_setting(spot: FormationSpot, role: &str) -> SlotSetting {
    SlotSetting { spot, slot: spot.slot(), role: role.into() }
}

/// Settings for a formation's spots, every role on Auto.
pub fn settings_for(spots: &[FormationSpot]) -> Vec<SlotSetting> {
    sort_spots(spots).into_iter().map(|s| slot_setting(s, AUTO)).collect()
}

/// Settings sorted into team sheet order.
pub fn sort_settings(slots: &[SlotSetting]) -> Vec<SlotSetting> {
    let spots: Vec<FormationSpot> = slots.iter().map(|s| s.spot).collect();
    sort_spots(&spots).into_iter().filter_map(|spot| slots.iter().find(|s| s.spot == spot).cloned()).collect()
}

/// The profile a slot is scored on.
#[derive(Clone, Debug, PartialEq)]
pub struct Role {
    pub id: String,
    pub name: String,
    pub weights: AttributeWeights,
    pub emphasis: WeightEmphasis,
}

/// The profile a slot is scored on: the chosen one, else the FM27 benchmark role for that position
/// (the user's saved copy of it when there is one).
pub fn resolve_role(slot: PositionSlot, role: &str, profiles: &[WeightProfile]) -> Role {
    let chosen = if role == AUTO { None } else { profiles.iter().find(|p| p.id == role) };
    if let Some(c) = chosen {
        return Role {
            id: c.id.clone(),
            name: c.name.clone(),
            weights: c.weights.clone(),
            emphasis: c.emphasis.unwrap_or(LEGACY_EMPHASIS),
        };
    }
    let def = default_slot_role(slot).def();
    match profiles.iter().find(|p| p.id == def.profile_id) {
        Some(saved) => Role {
            id: saved.id.clone(),
            name: saved.name.clone(),
            weights: saved.weights.clone(),
            emphasis: saved.emphasis.unwrap_or(WeightEmphasis::Linear),
        },
        None => Role {
            id: def.profile_id.into(),
            name: def.name.into(),
            weights: def.weights(),
            emphasis: WeightEmphasis::Linear,
        },
    }
}

/// A role name without the "FM27 · " prefix.
pub fn short_role(name: &str) -> &str {
    name.strip_prefix("FM27 · ").unwrap_or(name)
}

/// Eleven stored slot settings, or None when the value is not a valid formation. Settings saved before
/// the tactics pitch only have export positions; they are laid out on spots when possible.
pub fn parse_slot_settings(value: &serde_json::Value) -> Option<Vec<SlotSetting>> {
    let arr = value.as_array()?;
    if arr.len() != 11 {
        return None;
    }
    let role_of = |x: &serde_json::Value| x.get("role").and_then(|r| r.as_str()).unwrap_or(AUTO).to_string();
    let field = |x: &serde_json::Value, k: &str| x.get(k).and_then(|v| v.as_str()).map(str::to_string);

    let spots: Option<Vec<FormationSpot>> =
        arr.iter().map(|x| field(x, "spot").and_then(|s| FormationSpot::parse(&s))).collect();
    if let Some(spots) = spots {
        if !is_valid_formation(&spots) {
            return None;
        }
        let settings: Vec<SlotSetting> = arr.iter().zip(&spots).map(|(x, s)| slot_setting(*s, &role_of(x))).collect();
        return Some(sort_settings(&settings));
    }
    let slots: Option<Vec<PositionSlot>> =
        arr.iter().map(|x| field(x, "slot").and_then(|s| PositionSlot::parse(&s))).collect();
    if let Some(slots) = slots {
        let spots = spots_for_slots(&slots)?;
        let settings: Vec<SlotSetting> = arr.iter().zip(&spots).map(|(x, s)| slot_setting(*s, &role_of(x))).collect();
        return Some(sort_settings(&settings));
    }
    None
}
