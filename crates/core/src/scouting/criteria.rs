//! Search criteria for the Players list (port of scouting/criteria.ts). Every criterion uses a field
//! the import really has: natural positions from the Position column, age, FM's transfer value range
//! and the wage. They live in the URL, so a search can be linked to (from Squad) and saved as a view.

use crate::best_xi::money::Valuation;
use crate::player::PlayerAttributes;
use crate::position_slots::{PositionSlot, parse_position_slots};
use crate::scouting::fee::{FeeStatus, fee_status, fee_within, weekly_wage};
use crate::url_params::UrlParams;
use crate::util::{js_number, js_number_string, js_trim};
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerCriteria {
    /// Natural positions; a player matches when they can play any of them. Empty: any position.
    pub positions: Vec<PositionSlot>,
    pub min_age: Option<f64>,
    pub max_age: Option<f64>,
    /// Fee ceiling on the middle of FM's value range (0 for a confirmed free agent).
    pub max_fee: Option<f64>,
    /// With a fee ceiling: keep players whose fee the source does not give.
    pub include_unknown_fee: bool,
    pub max_wage: Option<f64>,
    /// With a wage ceiling: keep players whose wage the source does not give.
    pub include_unknown_wage: bool,
}

/// No criteria (`EMPTY_CRITERIA`).
pub fn empty_criteria() -> PlayerCriteria {
    PlayerCriteria::default()
}

pub const ALL_SLOTS: [PositionSlot; 14] = {
    use PositionSlot::*;
    [GK, DR, DC, DL, WBR, WBL, DM, MR, MC, ML, AMR, AMC, AML, ST]
};

/// URL parameter names, also what a saved view stores.
pub const CRITERIA_PARAMS: [&str; 7] = ["pos", "ageMin", "ageMax", "fee", "feeUnknown", "wage", "wageUnknown"];

fn num(v: Option<&str>) -> Option<f64> {
    let v = v?;
    if js_trim(v).is_empty() {
        return None;
    }
    let n = js_number(v);
    if n.is_finite() && n >= 0.0 { Some(n) } else { None }
}

pub fn criteria_from_params(sp: &UrlParams) -> PlayerCriteria {
    let mut positions: Vec<PositionSlot> = Vec::new();
    for s in sp.get("pos").unwrap_or("").split(',') {
        let s = js_trim(s).to_uppercase();
        if let Some(p) = ALL_SLOTS.iter().find(|p| p.as_str() == s)
            && !positions.contains(p)
        {
            positions.push(*p);
        }
    }
    PlayerCriteria {
        positions,
        min_age: num(sp.get("ageMin")),
        max_age: num(sp.get("ageMax")),
        max_fee: num(sp.get("fee")),
        include_unknown_fee: sp.get("feeUnknown") == Some("1"),
        max_wage: num(sp.get("wage")),
        include_unknown_wage: sp.get("wageUnknown") == Some("1"),
    }
}

/// Write `c` into `sp`, removing any criteria parameter it does not set.
pub fn write_criteria(sp: &mut UrlParams, c: &PlayerCriteria) {
    for k in CRITERIA_PARAMS {
        sp.delete(k);
    }
    if !c.positions.is_empty() {
        let pos: Vec<&str> = c.positions.iter().map(|p| p.as_str()).collect();
        sp.set("pos", &pos.join(","));
    }
    if let Some(v) = c.min_age {
        sp.set("ageMin", &js_number_string(v));
    }
    if let Some(v) = c.max_age {
        sp.set("ageMax", &js_number_string(v));
    }
    if let Some(v) = c.max_fee {
        sp.set("fee", &js_number_string(v));
        if c.include_unknown_fee {
            sp.set("feeUnknown", "1");
        }
    }
    if let Some(v) = c.max_wage {
        sp.set("wage", &js_number_string(v));
        if c.include_unknown_wage {
            sp.set("wageUnknown", "1");
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CriterionKey {
    Positions,
    Age,
    Fee,
    Wage,
}

/// The criteria in use, one per removable chip.
pub fn active_criteria(c: &PlayerCriteria) -> Vec<CriterionKey> {
    let mut out = Vec::new();
    if !c.positions.is_empty() {
        out.push(CriterionKey::Positions);
    }
    if c.min_age.is_some() || c.max_age.is_some() {
        out.push(CriterionKey::Age);
    }
    if c.max_fee.is_some() {
        out.push(CriterionKey::Fee);
    }
    if c.max_wage.is_some() {
        out.push(CriterionKey::Wage);
    }
    out
}

pub fn without_criterion(c: &PlayerCriteria, key: CriterionKey) -> PlayerCriteria {
    let mut out = c.clone();
    match key {
        CriterionKey::Positions => out.positions.clear(),
        CriterionKey::Age => {
            out.min_age = None;
            out.max_age = None;
        }
        CriterionKey::Fee => {
            out.max_fee = None;
            out.include_unknown_fee = false;
        }
        CriterionKey::Wage => {
            out.max_wage = None;
            out.include_unknown_wage = false;
        }
    }
    out
}

/// A predicate for some criteria; positions are parsed once per position string.
pub struct CriteriaMatcher {
    c: PlayerCriteria,
    slot_cache: RefCell<HashMap<String, Vec<PositionSlot>>>,
}

impl CriteriaMatcher {
    pub fn matches(&self, p: &PlayerAttributes) -> bool {
        let c = &self.c;
        if !c.positions.is_empty() {
            let mut cache = self.slot_cache.borrow_mut();
            if !cache.contains_key(p.position.as_str()) {
                cache.insert(p.position.clone(), parse_position_slots(&p.position));
            }
            let slots = &cache[p.position.as_str()];
            if !slots.iter().any(|s| c.positions.contains(s)) {
                return false;
            }
        }
        let age = p.age as f64;
        if c.min_age.is_some_and(|m| age < m) || c.max_age.is_some_and(|m| age > m) {
            return false;
        }
        if let Some(max_fee) = c.max_fee
            && !fee_within(fee_status(p), max_fee, c.include_unknown_fee, Valuation::Mid)
        {
            return false;
        }
        if let Some(max_wage) = c.max_wage {
            match weekly_wage(p) {
                None if !c.include_unknown_wage => return false,
                Some(w) if w > max_wage => return false,
                _ => {}
            }
        }
        true
    }
}

pub fn match_criteria(c: &PlayerCriteria) -> CriteriaMatcher {
    CriteriaMatcher { c: c.clone(), slot_cache: RefCell::new(HashMap::new()) }
}

/// How many players the fee and wage limits keep only because their value is unknown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnknownCostCounts {
    pub fee: usize,
    pub wage: usize,
}

pub fn unknown_cost_counts<'a>(players: impl IntoIterator<Item = &'a PlayerAttributes>) -> UnknownCostCounts {
    let mut out = UnknownCostCounts::default();
    for p in players {
        if fee_status(p) == FeeStatus::Unknown {
            out.fee += 1;
        }
        if weekly_wage(p).is_none() {
            out.wage += 1;
        }
    }
    out
}
