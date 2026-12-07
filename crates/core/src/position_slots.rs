//! Map an FM position string ("D/WB (R), DM, M (C)", "AM (RLC), ST (C)") to the pitch slots it covers,
//! for drawing a position map (port of position-slots.ts).

use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// A natural position as FM's export names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PositionSlot {
    GK,
    DL,
    DC,
    DR,
    WBL,
    WBR,
    DM,
    ML,
    MC,
    MR,
    AML,
    AMC,
    AMR,
    ST,
}

impl PositionSlot {
    pub const ALL: [PositionSlot; 14] = [
        PositionSlot::GK,
        PositionSlot::DL,
        PositionSlot::DC,
        PositionSlot::DR,
        PositionSlot::WBL,
        PositionSlot::WBR,
        PositionSlot::DM,
        PositionSlot::ML,
        PositionSlot::MC,
        PositionSlot::MR,
        PositionSlot::AML,
        PositionSlot::AMC,
        PositionSlot::AMR,
        PositionSlot::ST,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            PositionSlot::GK => "GK",
            PositionSlot::DL => "DL",
            PositionSlot::DC => "DC",
            PositionSlot::DR => "DR",
            PositionSlot::WBL => "WBL",
            PositionSlot::WBR => "WBR",
            PositionSlot::DM => "DM",
            PositionSlot::ML => "ML",
            PositionSlot::MC => "MC",
            PositionSlot::MR => "MR",
            PositionSlot::AML => "AML",
            PositionSlot::AMC => "AMC",
            PositionSlot::AMR => "AMR",
            PositionSlot::ST => "ST",
        }
    }

    pub fn parse(s: &str) -> Option<PositionSlot> {
        PositionSlot::ALL.into_iter().find(|p| p.as_str() == s)
    }

    /// Slot centre on a 68 x 100 vertical pitch (attacking upwards), `SLOT_XY`.
    pub const fn xy(self) -> (f64, f64) {
        match self {
            PositionSlot::ST => (34.0, 14.0),
            PositionSlot::AML => (10.0, 28.0),
            PositionSlot::AMC => (34.0, 30.0),
            PositionSlot::AMR => (58.0, 28.0),
            PositionSlot::ML => (10.0, 46.0),
            PositionSlot::MC => (34.0, 48.0),
            PositionSlot::MR => (58.0, 46.0),
            PositionSlot::WBL => (8.0, 62.0),
            PositionSlot::DM => (34.0, 63.0),
            PositionSlot::WBR => (60.0, 62.0),
            PositionSlot::DL => (12.0, 76.0),
            PositionSlot::DC => (34.0, 79.0),
            PositionSlot::DR => (56.0, 76.0),
            PositionSlot::GK => (34.0, 92.0),
        }
    }
}

impl std::fmt::Display for PositionSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One comma-separated token of a position string, upper-cased and matched against
/// `^([A-Z/]+)\s*(?:\(([RLC]+)\))?$`: the roles part and the sides part ("" when absent).
pub(crate) fn for_each_position_token(position: &str, mut f: impl FnMut(&str, &str)) {
    for raw in position.split(',') {
        let trimmed = crate::util::js_trim(raw);
        if trimmed.is_empty() {
            continue;
        }
        let token: Cow<str> = if trimmed.is_ascii() {
            if trimmed.bytes().any(|b| b.is_ascii_lowercase()) {
                Cow::Owned(trimmed.to_ascii_uppercase())
            } else {
                Cow::Borrowed(trimmed)
            }
        } else {
            Cow::Owned(trimmed.to_uppercase())
        };
        if let Some((roles, sides)) = match_token(&token) {
            f(roles, sides);
        }
    }
}

fn match_token(token: &str) -> Option<(&str, &str)> {
    let b = token.as_bytes();
    let roles_len = b.iter().take_while(|&&c| c.is_ascii_uppercase() || c == b'/').count();
    if roles_len == 0 {
        return None;
    }
    let roles = &token[..roles_len];
    let rest = token[roles_len..].trim_start_matches(char::is_whitespace);
    if rest.is_empty() {
        return Some((roles, ""));
    }
    let inner = rest.strip_prefix('(')?.strip_suffix(')')?;
    if inner.is_empty() || !inner.bytes().all(|c| matches!(c, b'R' | b'L' | b'C')) {
        return None;
    }
    Some((roles, inner))
}

/// The pitch slots a position string covers, in the order first named.
pub fn parse_position_slots(position: &str) -> Vec<PositionSlot> {
    use PositionSlot::*;
    let mut out: Vec<PositionSlot> = Vec::with_capacity(4);
    let mut add = |s: PositionSlot| {
        if !out.contains(&s) {
            out.push(s);
        }
    };
    for_each_position_token(position, |roles, sides| {
        for role in roles.split('/').filter(|r| !r.is_empty()) {
            let sided: Option<(PositionSlot, Option<PositionSlot>, PositionSlot)> = match role {
                "GK" => {
                    add(GK);
                    None
                }
                "DM" => {
                    add(DM);
                    None
                }
                "ST" => {
                    add(ST);
                    None
                }
                "D" => Some((DL, Some(DC), DR)),
                "WB" => Some((WBL, None, WBR)),
                "M" => Some((ML, Some(MC), MR)),
                "AM" => Some((AML, Some(AMC), AMR)),
                _ => None,
            };
            if let Some((l, c, r)) = sided {
                let wanted = if !sides.is_empty() {
                    sides
                } else if c.is_some() {
                    "C"
                } else {
                    "LR"
                };
                if wanted.contains('L') {
                    add(l);
                }
                if wanted.contains('R') {
                    add(r);
                }
                if let (true, Some(c)) = (wanted.contains('C'), c) {
                    add(c);
                }
            }
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::PositionSlot::*;
    use super::*;

    fn sorted(mut v: Vec<PositionSlot>) -> Vec<&'static str> {
        let mut s: Vec<&str> = v.drain(..).map(|p| p.as_str()).collect();
        s.sort();
        s
    }

    #[test]
    fn sided_roles_expand_to_each_listed_side() {
        assert_eq!(sorted(parse_position_slots("AM (RLC), ST (C)")), vec!["AMC", "AML", "AMR", "ST"]);
    }

    #[test]
    fn shared_sides_apply_to_every_role_in_a_slash_group() {
        assert_eq!(sorted(parse_position_slots("D/WB (R), DM, M (C)")), vec!["DM", "DR", "MC", "WBR"]);
    }

    #[test]
    fn unsided_roles_default_to_the_centre() {
        assert_eq!(parse_position_slots("GK"), vec![GK]);
        assert_eq!(parse_position_slots("M"), vec![MC]);
        assert_eq!(sorted(parse_position_slots("WB")), vec!["WBL", "WBR"]);
    }

    #[test]
    fn ignores_unknown_tokens_and_blanks() {
        assert_eq!(parse_position_slots(", ??? , ST"), vec![ST]);
    }
}
