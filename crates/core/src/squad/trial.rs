//! One hypothetical signing (port of squad/trial.ts): the squad analysed as it is and again with one
//! extra player, both with the same formation, roles and score basis. This summarises what changes.

use crate::squad::analysis::{Pick, SquadAnalysis};

#[derive(Clone, Debug, PartialEq)]
pub struct SlotChange {
    pub index: usize,
    pub before: Option<Pick>,
    pub after: Option<Pick>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AverageChange {
    pub before: Option<f64>,
    pub after: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SigningTrial {
    /// Slot the signing starts at in the new first eleven, or None when they would not start.
    pub starts_at: Option<usize>,
    /// Slot the signing backs up in the new second eleven, when they do not start.
    pub covers_at: Option<usize>,
    /// First eleven slots whose starter changes (the signing's slot and any reshuffle).
    pub first_xi: Vec<SlotChange>,
    /// Second eleven slots whose player changes.
    pub second_xi: Vec<SlotChange>,
    /// Starters before who are no longer in the first eleven.
    pub dropped: Vec<String>,
    pub first_average: AverageChange,
    pub second_average: AverageChange,
}

fn changes(before: &[Option<&Pick>], after: &[Option<&Pick>]) -> Vec<SlotChange> {
    before
        .iter()
        .enumerate()
        .filter(|(i, b)| b.map(|p| &p.id) != after.get(*i).copied().flatten().map(|p| &p.id))
        .map(|(i, b)| SlotChange { index: i, before: b.cloned(), after: after.get(i).copied().flatten().cloned() })
        .collect()
}

pub fn compare_trial(before: &SquadAnalysis, after: &SquadAnalysis, signing_id: &str) -> SigningTrial {
    let first_before: Vec<Option<&Pick>> = before.slots.iter().map(|s| s.starter.as_ref()).collect();
    let first_after: Vec<Option<&Pick>> = after.slots.iter().map(|s| s.starter.as_ref()).collect();
    let second_before: Vec<Option<&Pick>> = before.slots.iter().map(|s| s.backup.as_ref()).collect();
    let second_after: Vec<Option<&Pick>> = after.slots.iter().map(|s| s.backup.as_ref()).collect();
    let starts_at = first_after.iter().position(|p| p.is_some_and(|p| p.id == signing_id));
    let covers_at = second_after.iter().position(|p| p.is_some_and(|p| p.id == signing_id));
    let after_ids: Vec<&str> = first_after.iter().flatten().map(|p| p.id.as_str()).collect();
    SigningTrial {
        starts_at,
        covers_at: if starts_at.is_none() { covers_at } else { None },
        first_xi: changes(&first_before, &first_after),
        second_xi: changes(&second_before, &second_after),
        dropped: first_before
            .iter()
            .flatten()
            .filter(|p| !after_ids.contains(&p.id.as_str()))
            .map(|p| p.id.clone())
            .collect(),
        first_average: AverageChange { before: before.first_xi.average, after: after.first_xi.average },
        second_average: AverageChange { before: before.second_xi.average, after: after.second_xi.average },
    }
}
