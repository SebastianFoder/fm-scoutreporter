//! One player or staff member as read from memory, before it is written out.

use std::sync::Arc;

use crate::fields::{JOB_PREF_GROUPS, PLAYER_ATTRS, PLAYER_HIDDEN_ATTRS, POSITIONS, STAFF_ATTR_KEYS};

/// Club, division and nation names: shared by many people, read once per scan.
pub type Name = Arc<str>;

/// A value of a keyed set (attributes, positions): -1 = not set.
pub const UNSET: i8 = -1;

#[derive(Debug, Clone)]
pub struct Person {
    pub uid: u32,
    pub is_player: bool,
    pub name: Option<String>,
    pub birth_year: i32,
    pub birth_doy: i32,
    pub age: i32,
    pub nationality: Option<Name>,
    pub nation_id: u32,
    /// 1 = female
    pub gender: i32,

    /// Where the person plays now (squad walk), falling back to the contract's club.
    pub club: Option<Name>,
    /// The club holding the contract; differs from `club` for loans.
    pub owner_club: Option<Name>,
    pub division: Option<Name>,
    /// 0 = first team, ~3 = reserves, 10+ = youth; -1 = unknown
    pub team_type: i32,
    pub club_rep: i32,

    pub ca: i32,
    pub pa: i32,
    /// GBP per week, -1 = unknown
    pub wage: i64,
    /// yyyy-MM-dd
    pub contract_expires: Option<String>,
    pub cur_rep: i32,
    pub world_rep: i32,

    // Personality (raw 1..20, 0 = unknown).
    pub ambition: i32,
    pub loyalty: i32,
    pub professionalism: i32,
    pub adaptability: i32,
    pub pressure: i32,
    pub sportsmanship: i32,
    pub temperament: i32,
    pub controversy: i32,

    // Players: values in the order of fields::PLAYER_ATTRS, PLAYER_HIDDEN_ATTRS and POSITIONS.
    pub attributes: [i8; PLAYER_ATTRS.len()],
    pub hidden: [i8; PLAYER_HIDDEN_ATTRS.len()],
    pub positions: [i8; POSITIONS.len()],
    pub foot_left: i32,
    pub foot_right: i32,
    pub height: i32,
    pub value: i64,
    pub asking_price: i64,
    pub listed: bool,
    pub loan_listed: bool,
    pub not_for_sale: bool,
    pub set_for_release: bool,

    // Staff
    pub job: Option<&'static str>,
    pub job_id: i32,
    pub preferred_jobs: Vec<i32>,
    pub job_preferences: Option<[u8; JOB_PREF_GROUPS]>,
    /// In the order of fields::STAFF_ATTR_KEYS.
    pub staff_attributes: [i8; STAFF_ATTR_KEYS.len()],

    /// In the result of FM's player or staff search at scan time (see fields::SEARCH_SESSION_TYPE).
    pub in_search: bool,

    /// Memory address of the person part (used to walk contracts and squads).
    pub person_addr: u64,
}

impl Default for Person {
    fn default() -> Self {
        Person {
            uid: 0,
            is_player: false,
            name: None,
            birth_year: 0,
            birth_doy: 0,
            age: 0,
            nationality: None,
            nation_id: 0,
            gender: 0,
            club: None,
            owner_club: None,
            division: None,
            team_type: -1,
            club_rep: 0,
            ca: 0,
            pa: 0,
            wage: -1,
            contract_expires: None,
            cur_rep: 0,
            world_rep: 0,
            ambition: 0,
            loyalty: 0,
            professionalism: 0,
            adaptability: 0,
            pressure: 0,
            sportsmanship: 0,
            temperament: 0,
            controversy: 0,
            attributes: [UNSET; PLAYER_ATTRS.len()],
            hidden: [UNSET; PLAYER_HIDDEN_ATTRS.len()],
            positions: [UNSET; POSITIONS.len()],
            foot_left: 0,
            foot_right: 0,
            height: 0,
            value: -1,
            asking_price: -1,
            listed: false,
            loan_listed: false,
            not_for_sale: false,
            set_for_release: false,
            job: None,
            job_id: 0,
            preferred_jobs: Vec::new(),
            job_preferences: None,
            staff_attributes: [UNSET; STAFF_ATTR_KEYS.len()],
            in_search: false,
            person_addr: 0,
        }
    }
}

fn index_of<T>(keys: &[(&str, T)], key: &str) -> Option<usize> {
    keys.iter().position(|(k, _)| *k == key)
}

impl Person {
    /// A player attribute by key (None when not set or unknown).
    pub fn attribute(&self, key: &str) -> Option<i32> {
        index_of(&PLAYER_ATTRS, key).map(|i| self.attributes[i]).filter(|&v| v != UNSET).map(i32::from)
    }
    pub fn set_attribute(&mut self, key: &str, v: i32) {
        let i = index_of(&PLAYER_ATTRS, key).expect("player attribute");
        self.attributes[i] = v as i8;
    }
    pub fn hidden_attribute(&self, key: &str) -> Option<i32> {
        index_of(&PLAYER_HIDDEN_ATTRS, key).map(|i| self.hidden[i]).filter(|&v| v != UNSET).map(i32::from)
    }
    pub fn set_hidden(&mut self, key: &str, v: i32) {
        let i = index_of(&PLAYER_HIDDEN_ATTRS, key).expect("hidden attribute");
        self.hidden[i] = v as i8;
    }
    pub fn position(&self, key: &str) -> Option<i32> {
        index_of(&POSITIONS, key).map(|i| self.positions[i]).filter(|&v| v != UNSET).map(i32::from)
    }
    pub fn set_position(&mut self, key: &str, v: i32) {
        let i = index_of(&POSITIONS, key).expect("position");
        self.positions[i] = v as i8;
    }
    pub fn staff_attribute(&self, key: &str) -> Option<i32> {
        STAFF_ATTR_KEYS.iter().position(|k| *k == key).map(|i| self.staff_attributes[i]).filter(|&v| v != UNSET).map(i32::from)
    }
    pub fn set_staff_attribute(&mut self, key: &str, v: i32) {
        let i = STAFF_ATTR_KEYS.iter().position(|k| *k == key).expect("staff attribute");
        self.staff_attributes[i] = v as i8;
    }

    /// The set (key, value) pairs of a keyed set, in key order.
    pub fn entries<'a>(keys: impl Iterator<Item = &'static str> + 'a, values: &'a [i8]) -> impl Iterator<Item = (&'static str, i32)> + 'a {
        keys.zip(values.iter()).filter(|(_, v)| **v != UNSET).map(|(k, v)| (k, *v as i32))
    }

    pub fn attribute_entries(&self) -> impl Iterator<Item = (&'static str, i32)> + '_ {
        Self::entries(PLAYER_ATTRS.iter().map(|a| a.0), &self.attributes)
    }
    pub fn hidden_entries(&self) -> impl Iterator<Item = (&'static str, i32)> + '_ {
        Self::entries(PLAYER_HIDDEN_ATTRS.iter().map(|a| a.0), &self.hidden)
    }
    pub fn position_entries(&self) -> impl Iterator<Item = (&'static str, i32)> + '_ {
        Self::entries(POSITIONS.iter().map(|a| a.0), &self.positions)
    }
    pub fn staff_attribute_entries(&self) -> impl Iterator<Item = (&'static str, i32)> + '_ {
        Self::entries(STAFF_ATTR_KEYS.iter().copied(), &self.staff_attributes)
    }

    /// A personality value by key (0 = unknown or no such key).
    pub fn personality(&self, key: &str) -> i32 {
        match key {
            "ambition" => self.ambition,
            "loyalty" => self.loyalty,
            "professionalism" => self.professionalism,
            "adaptability" => self.adaptability,
            "pressure" => self.pressure,
            "sportsmanship" => self.sportsmanship,
            "temperament" => self.temperament,
            "controversy" => self.controversy,
            _ => 0,
        }
    }

    /// The birth date as yyyy-MM-dd, None when unknown.
    pub fn birth_date(&self) -> Option<String> {
        (self.birth_year > 0).then(|| crate::date::Date::from_ordinal(self.birth_year, self.birth_doy).iso())
    }
}

/// Shorthand for an optional shared name.
pub fn name(s: &str) -> Option<Name> {
    Some(Arc::from(s))
}
