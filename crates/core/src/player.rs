//! An imported player (port of types/player-attributes.ts, players.ts, parser/attribute-grouper.ts).

use crate::attributes::{AttributeGroup, AttributeKey, Attributes};
use crate::fm27::potential::PotentialProjection;
use serde::{Deserialize, Serialize};

/// One parsed export row (or scan record). Serialises exactly like the TypeScript
/// `PlayerAttributes` object: flat camelCase fields, attributes included.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerAttributes {
    pub player: String,
    /// e.g. "31/12/2030".
    #[serde(default)]
    pub expires: String,
    /// e.g. "€1.9K p/w"; None for "N/A".
    #[serde(default)]
    pub wage: Option<String>,
    /// e.g. "Very Strong".
    #[serde(default)]
    pub right_foot: String,
    #[serde(default)]
    pub left_foot: String,
    #[serde(default)]
    pub age: u16,
    #[serde(default)]
    pub eu_national: bool,
    /// Only in Hidden Attributes view exports; None when the column is missing or hidden.
    #[serde(default)]
    pub professionalism: Option<u8>,
    /// "CA".
    #[serde(default)]
    pub current_ability: Option<i16>,
    /// "PA". FM stores ranges as negative numbers in its database.
    #[serde(default)]
    pub potential_ability: Option<i16>,
    /// e.g. "AM (R), ST (C)".
    #[serde(default)]
    pub position: String,
    /// Kept as a string, as in the export.
    pub unique_id: String,
    /// e.g. "€140K - €1.4M"; None for "€0".
    #[serde(default)]
    pub transfer_value_range: Option<String>,
    /// Confirmed free agent: only a desktop scan can tell. CSV imports never set this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_agent: Option<bool>,
    /// Attributes FM did not show exactly (a partly scouted player). A range ("12-15") is stored
    /// as its rounded midpoint; an unknown cell stays 0. None when every attribute is exact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimated_attributes: Option<Vec<AttributeKey>>,
    /// The 47 attributes, flattened into the object like the TypeScript fields.
    #[serde(flatten)]
    pub attrs: Attributes,
}

impl PlayerAttributes {
    #[inline]
    pub fn attr(&self, k: AttributeKey) -> u8 {
        self.attrs[k]
    }

    pub fn is_estimated(&self, k: AttributeKey) -> bool {
        self.estimated_attributes.as_ref().is_some_and(|v| v.contains(&k))
    }
}

/// One imported player: the parsed row and (with CA/PA) its projection at potential
/// (`PlayerWithGroups` in TypeScript). The grouped view is [`Player::group`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Player {
    pub raw: PlayerAttributes,
    /// Projected attributes at PA; only for Hidden Attributes view exports (CA + PA columns).
    #[serde(default)]
    pub potential: Option<PotentialProjection>,
}

impl Player {
    pub fn new(raw: PlayerAttributes) -> Self {
        Player { raw, potential: None }
    }

    /// `getPlayerAttributeValue` / `getGroupedAttributeValue`.
    #[inline]
    pub fn attr(&self, k: AttributeKey) -> u8 {
        self.raw.attrs[k]
    }

    /// The group's (key, value) pairs, for display (`grouped.technical` etc.).
    pub fn group(&self, g: AttributeGroup) -> impl Iterator<Item = (AttributeKey, u8)> + '_ {
        g.keys().iter().map(move |&k| (k, self.raw.attrs[k]))
    }
}
