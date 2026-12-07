//! What a player would cost to sign, as far as the source says (port of scouting/fee.ts).
//!
//! FM's CSV export writes "€0" (or leaves the cell blank) whenever it has no valuation for a player:
//! unscouted players, youth players and contracted players alike. That is not a free transfer, so it
//! reads as "unknown". Only a desktop scan can confirm a free agent (the player has no club).

use crate::best_xi::money::{TransferValue, Valuation, parse_transfer_value, parse_weekly_wage, value_estimate};
use crate::player::PlayerAttributes;
use crate::util::js_trim;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FeeStatus {
    Range {
        low: f64,
        high: f64,
    },
    /// Confirmed free agent: no club in a desktop scan.
    Free,
    /// The source gives no fee ("€0", blank, "N/A").
    Unknown,
    /// A value FM will not put a number on ("Not for Sale").
    NotForSale,
}

/// The fee status of a transfer value cell and the scan's free-agent flag.
pub fn fee_status_of(transfer_value_range: Option<&str>, free_agent: bool) -> FeeStatus {
    if free_agent {
        return FeeStatus::Free;
    }
    match parse_transfer_value(transfer_value_range) {
        TransferValue::Range { low, high } => FeeStatus::Range { low, high },
        TransferValue::Unavailable if transfer_value_range.is_none_or(|t| js_trim(t).to_uppercase() != "N/A") => {
            FeeStatus::NotForSale
        }
        _ => FeeStatus::Unknown,
    }
}

pub fn fee_status(p: &PlayerAttributes) -> FeeStatus {
    fee_status_of(p.transfer_value_range.as_deref(), p.free_agent == Some(true))
}

/// The one figure a fee counts for (the chosen point of a range, 0 for a free agent); None when there is none.
pub fn fee_amount(f: FeeStatus, valuation: Valuation) -> Option<f64> {
    match f {
        FeeStatus::Range { low, high } => Some(value_estimate(low, high, valuation)),
        FeeStatus::Free => Some(0.0),
        _ => None,
    }
}

/// Whether a fee fits under `max` (the range midpoint by default). Unknown fees only fit when the
/// caller asks for them explicitly; "Not for Sale" never fits a fee limit.
pub fn fee_within(f: FeeStatus, max: f64, include_unknown: bool, valuation: Valuation) -> bool {
    if f == FeeStatus::Unknown {
        return include_unknown;
    }
    fee_amount(f, valuation).is_some_and(|a| a <= max)
}

/// Weekly wage, or None when the source has none.
pub fn weekly_wage(p: &PlayerAttributes) -> Option<f64> {
    parse_weekly_wage(p.wage.as_deref())
}
