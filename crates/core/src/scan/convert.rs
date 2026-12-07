//! Turn a desktop scan into the same records the CSV parsers produce (port of scan/convert.ts), so
//! scoring, Wonderkid, Best XI, Squad and Staff mode work on a scan unchanged. Strings are formatted
//! the way FM's export writes them (positions, money, dates), because parts of the app read those
//! strings.

use crate::attributes::AttributeKey;
use crate::player::PlayerAttributes;
use crate::scan::schema::{JOB_GROUPS, ScanPlayer, ScanPositionKey, ScanPositions, ScanStaff};
use crate::staff::staff_attributes::{STAFF_ATTRIBUTE_COUNT, STAFF_ATTRIBUTES, StaffAttributeKey, StaffRating, band_for_value};
use crate::staff::staff_parser::StaffMember;

/// A position counts once FM rates the player Accomplished there (15+), like FM's position column.
pub const PLAYABLE_RATING: u8 = 15;

/// One line of the pitch in FM's order, with the spot per side (right, left, centre).
struct Line {
    label: &'static str,
    /// R, L, C.
    spots: [Option<ScanPositionKey>; 3],
}

const SIDES: [char; 3] = ['R', 'L', 'C'];

const LINES: [Line; 7] = {
    use ScanPositionKey::*;
    [
        Line { label: "GK", spots: [None, None, Some(GK)] },
        Line { label: "D", spots: [Some(DR), Some(DL), Some(DC)] },
        Line { label: "WB", spots: [Some(WBR), Some(WBL), None] },
        Line { label: "DM", spots: [None, None, Some(DM)] },
        Line { label: "M", spots: [Some(MR), Some(ML), Some(MC)] },
        Line { label: "AM", spots: [Some(AMR), Some(AML), Some(AMC)] },
        Line { label: "ST", spots: [None, None, Some(ST)] },
    ]
};

/// FM's position string ("D (RC), DM, M (C)") from position ratings, with the default minimum
/// ([`PLAYABLE_RATING`]).
pub fn position_string(ratings: &ScanPositions) -> String {
    position_string_min(ratings, PLAYABLE_RATING)
}

/// FM's position string from position ratings. Single-spot lines (GK, DM) have no sides, matching
/// the export. With no position at `min` or above, the best-rated one is used.
pub fn position_string_min(ratings: &ScanPositions, min: u8) -> String {
    let best = ratings.0.iter().map(|v| v.unwrap_or(0)).max().unwrap_or(0);
    let threshold = if best >= min { min } else { best };
    if threshold == 0 {
        return String::new();
    }
    let mut parts: Vec<String> = Vec::new();
    for line in &LINES {
        let sides: String = SIDES
            .iter()
            .zip(line.spots)
            .filter(|(_, spot)| spot.is_some_and(|s| ratings.value(s) >= threshold))
            .map(|(c, _)| *c)
            .collect();
        if sides.is_empty() {
            continue;
        }
        let single = line.spots.iter().filter(|s| s.is_some()).count() == 1;
        parts.push(if single { line.label.to_string() } else { format!("{} ({sides})", line.label) });
    }
    parts.join(", ")
}

/// FM's foot words from the 1..20 foot rating.
pub fn foot_word(rating: u8) -> &'static str {
    match rating {
        18.. => "Very Strong",
        15.. => "Strong",
        12.. => "Fairly Strong",
        9.. => "Reasonable",
        5.. => "Weak",
        _ => "Very Weak",
    }
}

/// "2030-06-30" -> "30/06/2030", as FM's export writes dates; "" for anything else.
pub fn fm_date(iso: Option<&str>) -> String {
    let Some(s) = iso else { return String::new() };
    let b = s.as_bytes();
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    if b.len() == 10 && b[4] == b'-' && b[7] == b'-' && digits(0..4) && digits(5..7) && digits(8..10) {
        format!("{}/{}/{}", &s[8..10], &s[5..7], &s[0..4])
    } else {
        String::new()
    }
}

/// EU member states (English names, lower case; FM in another language reports nations in that
/// language).
const EU_NATIONS: [&str; 30] = [
    "austria", "belgium", "bulgaria", "croatia", "cyprus", "czech republic", "czechia", "denmark", "estonia", "finland",
    "france", "germany", "greece", "hungary", "ireland", "republic of ireland", "italy", "latvia", "lithuania",
    "luxembourg", "malta", "netherlands", "holland", "poland", "portugal", "romania", "slovakia", "slovenia", "spain",
    "sweden",
];

pub fn is_eu_nation(nation: Option<&str>) -> bool {
    nation.is_some_and(|n| EU_NATIONS.contains(&n.trim().to_lowercase().as_str()))
}

const GBP: &str = "£";

/// A whole number with "," thousands separators (en-GB).
fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if n < 0 {
        out.push('-');
    }
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// "£4,138": wages stay exact (the export rounds them, the scan does not).
pub fn exact_money(amount: i64) -> String {
    format!("{GBP}{}", grouped(amount))
}

/// A scanned player as the CSV parser would have produced it (with CA, PA and Professionalism).
pub fn scan_player_to_attributes(p: &ScanPlayer) -> PlayerAttributes {
    let mut out = PlayerAttributes {
        player: p.name.clone(),
        unique_id: p.uid.to_string(),
        position: position_string(&p.positions),
        age: p.age.unwrap_or(0),
        eu_national: is_eu_nation(p.nationality.as_deref()),
        expires: fm_date(p.contract_expires.as_deref()),
        wage: p.wage.map(|w| format!("{} p/w", exact_money(w))),
        transfer_value_range: p.value.map(|v| crate::best_xi::money::format_money(v as f64, GBP, None)),
        free_agent: p.club.is_none().then_some(true),
        right_foot: foot_word(p.foot.right).to_string(),
        left_foot: foot_word(p.foot.left).to_string(),
        professionalism: p.personality.professionalism,
        current_ability: Some(p.ca),
        potential_ability: Some(p.pa),
        ..Default::default()
    };
    for k in AttributeKey::ALL {
        out.attrs[k] = p.attributes.value(k);
    }
    out
}

/// The preferred job name: the top preference group, else the current job.
pub fn preferred_job_name(s: &ScanStaff) -> String {
    for &g in &s.preferred_jobs {
        if let Some(name) = JOB_GROUPS.get(g as usize).filter(|n| !n.is_empty()) {
            return name.to_string();
        }
    }
    s.job.clone().unwrap_or_default()
}

fn exact_rating(value: Option<u8>) -> Option<StaffRating> {
    let v = value.filter(|v| (1..=20).contains(v))? as f64;
    Some(StaffRating { band: band_for_value(v), value: v, exact: true })
}

/// A scanned staff member as the Staff CSV parser would have produced it, with exact 1..20 ratings.
pub fn scan_staff_to_member(s: &ScanStaff) -> StaffMember {
    let mut member = StaffMember {
        unique_id: s.uid.to_string(),
        name: s.name.clone(),
        status: if s.club.as_deref().is_some_and(|c| !c.is_empty()) { String::new() } else { "FrA".into() },
        preferred_job: preferred_job_name(s),
        club: s.club.clone().unwrap_or_default(),
        personality: String::new(),
        eu_national: is_eu_nation(s.nationality.as_deref()),
        age: s.age,
        nationality: s.nationality.clone().unwrap_or_default(),
        ..Default::default()
    };
    for def in &STAFF_ATTRIBUTES {
        member.attributes[def.key] = exact_rating(s.attributes.get_by_name(def.key.as_str()));
    }
    member
}

/// Staff attributes a scan always has (every key the app knows), in display order.
pub fn scan_staff_columns() -> [StaffAttributeKey; STAFF_ATTRIBUTE_COUNT] {
    std::array::from_fn(|i| STAFF_ATTRIBUTES[i].key)
}

pub fn scan_staff(staff: &[ScanStaff]) -> Vec<StaffMember> {
    staff.iter().map(scan_staff_to_member).collect()
}

/// Keep only players at this club (squad mode).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScanFilter {
    pub club: Option<String>,
}

pub fn scan_players(players: &[ScanPlayer], filter: &ScanFilter) -> Vec<PlayerAttributes> {
    match filter.club.as_deref().filter(|c| !c.is_empty()) {
        Some(club) => players.iter().filter(|p| p.club.as_deref() == Some(club)).map(scan_player_to_attributes).collect(),
        None => players.iter().map(scan_player_to_attributes).collect(),
    }
}

/// Unique IDs of the players `club` owns who are out on loan at another club.
pub fn scan_loaned_out(players: &[ScanPlayer], club: &str) -> Vec<String> {
    players
        .iter()
        .filter(|p| p.owner_club.as_deref() == Some(club) && p.club.as_deref() != Some(club))
        .map(|p| p.uid.to_string())
        .collect()
}
