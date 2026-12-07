//! Formations on FM's tactics pitch (port of best-xi/formations.ts).

use crate::fm27::benchmarks::Fm27Role;
use crate::position_slots::PositionSlot;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Pitch slots from the back, right to left (the order FM lists a team sheet).
pub const SLOT_ORDER: [PositionSlot; 14] = {
    use PositionSlot::*;
    [GK, DR, DC, DL, WBR, WBL, DM, MR, MC, ML, AMR, AMC, AML, ST]
};

/// "D (R)", "WB (L)"...
pub const fn slot_label(s: PositionSlot) -> &'static str {
    use PositionSlot::*;
    match s {
        GK => "GK",
        DR => "D (R)",
        DC => "D (C)",
        DL => "D (L)",
        WBR => "WB (R)",
        WBL => "WB (L)",
        DM => "DM",
        MR => "M (R)",
        MC => "M (C)",
        ML => "M (L)",
        AMR => "AM (R)",
        AMC => "AM (C)",
        AML => "AM (L)",
        ST => "ST",
    }
}

/// FM27 benchmark role a slot is scored on unless the user picks another profile.
pub const fn default_slot_role(s: PositionSlot) -> Fm27Role {
    use PositionSlot::*;
    match s {
        GK => Fm27Role::GK,
        DC => Fm27Role::CB,
        DR | DL | WBR | WBL => Fm27Role::WB,
        DM | MC => Fm27Role::DM,
        MR | ML | AMR | AMC | AML => Fm27Role::Ten,
        ST => Fm27Role::Nine,
    }
}

/// The spots of FM's tactics pitch: five lanes on the defence, wing-back / defensive midfield,
/// midfield and attacking midfield lines, three up front, and the keeper. Codes are FM's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FormationSpot {
    GK,
    DL,
    DCL,
    DC,
    DCR,
    DR,
    WBL,
    DMCL,
    DMC,
    DMCR,
    WBR,
    ML,
    MCL,
    MC,
    MCR,
    MR,
    AML,
    AMCL,
    AMC,
    AMCR,
    AMR,
    STCL,
    STC,
    STCR,
}

impl FormationSpot {
    pub const ALL: [FormationSpot; 24] = {
        use FormationSpot::*;
        [
            GK, DL, DCL, DC, DCR, DR, WBL, DMCL, DMC, DMCR, WBR, ML, MCL, MC, MCR, MR, AML, AMCL, AMC, AMCR, AMR, STCL,
            STC, STCR,
        ]
    };

    pub fn as_str(self) -> &'static str {
        use FormationSpot::*;
        match self {
            GK => "GK",
            DL => "DL",
            DCL => "DCL",
            DC => "DC",
            DCR => "DCR",
            DR => "DR",
            WBL => "WBL",
            DMCL => "DMCL",
            DMC => "DMC",
            DMCR => "DMCR",
            WBR => "WBR",
            ML => "ML",
            MCL => "MCL",
            MC => "MC",
            MCR => "MCR",
            MR => "MR",
            AML => "AML",
            AMCL => "AMCL",
            AMC => "AMC",
            AMCR => "AMCR",
            AMR => "AMR",
            STCL => "STCL",
            STC => "STC",
            STCR => "STCR",
        }
    }

    pub fn parse(s: &str) -> Option<FormationSpot> {
        FormationSpot::ALL.into_iter().find(|f| f.as_str() == s)
    }

    /// The export position a spot needs (`SPOT_SLOT`): all three centre-backs need D (C), and so on.
    pub const fn slot(self) -> PositionSlot {
        use FormationSpot::*;
        match self {
            GK => PositionSlot::GK,
            DL => PositionSlot::DL,
            DCL | DC | DCR => PositionSlot::DC,
            DR => PositionSlot::DR,
            WBL => PositionSlot::WBL,
            DMCL | DMC | DMCR => PositionSlot::DM,
            WBR => PositionSlot::WBR,
            ML => PositionSlot::ML,
            MCL | MC | MCR => PositionSlot::MC,
            MR => PositionSlot::MR,
            AML => PositionSlot::AML,
            AMCL | AMC | AMCR => PositionSlot::AMC,
            AMR => PositionSlot::AMR,
            STCL | STC | STCR => PositionSlot::ST,
        }
    }

    /// Spot centre on the 68 x 100 vertical pitch (attacking upwards), `SPOT_XY`.
    pub fn xy(self) -> (f64, f64) {
        for (r, row) in PITCH_ROWS.iter().enumerate() {
            for (lane, spot) in row.iter().enumerate() {
                if *spot == Some(self) {
                    return (LANE_X[lane], ROW_Y[r]);
                }
            }
        }
        (0.0, 0.0)
    }

    /// Index in team sheet order ([`SPOT_ORDER`]).
    pub fn order(self) -> usize {
        SPOT_ORDER.iter().position(|s| *s == self).unwrap_or(usize::MAX)
    }
}

impl std::fmt::Display for FormationSpot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The lines of the tactics pitch from the front, each left to right; None where FM has no spot.
pub const PITCH_ROWS: [[Option<FormationSpot>; 5]; 6] = {
    use FormationSpot::*;
    [
        [None, Some(STCL), Some(STC), Some(STCR), None],
        [Some(AML), Some(AMCL), Some(AMC), Some(AMCR), Some(AMR)],
        [Some(ML), Some(MCL), Some(MC), Some(MCR), Some(MR)],
        [Some(WBL), Some(DMCL), Some(DMC), Some(DMCR), Some(WBR)],
        [Some(DL), Some(DCL), Some(DC), Some(DCR), Some(DR)],
        [None, None, Some(GK), None, None],
    ]
};

/// Every spot from the back, right to left: FM's team sheet order.
pub const SPOT_ORDER: [FormationSpot; 24] = {
    use FormationSpot::*;
    [
        GK, DR, DCR, DC, DCL, DL, WBR, DMCR, DMC, DMCL, WBL, MR, MCR, MC, MCL, ML, AMR, AMCR, AMC, AMCL, AML, STCR,
        STC, STCL,
    ]
};

const LANE_X: [f64; 5] = [7.0, 20.5, 34.0, 47.5, 61.0];
const ROW_Y: [f64; 6] = [13.0, 29.0, 46.0, 62.0, 78.0, 92.0];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Formation {
    pub id: String,
    pub name: String,
    /// Eleven distinct spots in team sheet order, one of them GK.
    pub spots: Vec<FormationSpot>,
    /// The export position each spot needs.
    pub slots: Vec<PositionSlot>,
}

/// Spots sorted into team sheet order.
pub fn sort_spots(spots: &[FormationSpot]) -> Vec<FormationSpot> {
    let mut out = spots.to_vec();
    out.sort_by_key(|s| s.order());
    out
}

/// A formation from space-separated spot codes ("GK DR DCR ..."); unknown codes are skipped.
pub fn formation(id: &str, name: &str, spots: &str) -> Formation {
    let parsed: Vec<FormationSpot> = spots.split_whitespace().filter_map(FormationSpot::parse).collect();
    let list = sort_spots(&parsed);
    let slots = list.iter().map(|s| s.slot()).collect();
    Formation { id: id.into(), name: name.into(), spots: list, slots }
}

/// Eleven distinct spots with exactly one keeper.
pub fn is_valid_formation(spots: &[FormationSpot]) -> bool {
    if spots.len() != 11 {
        return false;
    }
    let mut seen = [false; 24];
    for s in spots {
        let i = *s as usize;
        if seen[i] {
            return false;
        }
        seen[i] = true;
    }
    spots.iter().filter(|s| **s == FormationSpot::GK).count() == 1
}

/// FM's preset formations, named the way FM's tactics screen names them.
pub fn formations() -> &'static [Formation] {
    static LIST: OnceLock<Vec<Formation>> = OnceLock::new();
    LIST.get_or_init(|| {
        [
            ("4-2-3-1", "4-2-3-1 DM AM Wide", "GK DR DCR DCL DL DMCR DMCL AMR AMC AML STC"),
            ("4-2-3-1-narrow", "4-2-3-1 DM AM Narrow", "GK DR DCR DCL DL DMCR DMCL AMCR AMC AMCL STC"),
            ("4-3-3", "4-3-3 DM Wide", "GK DR DCR DCL DL DMC MCR MCL AMR AML STC"),
            ("4-3-3-wide", "4-3-3 Wide", "GK DR DCR DCL DL MCR MC MCL AMR AML STC"),
            ("4-1-4-1", "4-1-4-1 DM Wide", "GK DR DCR DCL DL DMC MR MCR MCL ML STC"),
            ("4-4-2", "4-4-2", "GK DR DCR DCL DL MR MCR MCL ML STCR STCL"),
            ("4-4-1-1", "4-4-1-1", "GK DR DCR DCL DL MR MCR MCL ML AMC STC"),
            ("4-4-2-dm", "4-4-2 DM Wide", "GK DR DCR DCL DL DMCR DMCL MR ML STCR STCL"),
            ("4-1-2-1-2", "4-1-2-1-2 DM AM Narrow (diamond)", "GK DR DCR DCL DL DMC MCR MCL AMC STCR STCL"),
            ("4-3-1-2", "4-3-1-2 Narrow", "GK DR DCR DCL DL MCR MC MCL AMC STCR STCL"),
            ("4-3-2-1", "4-3-2-1 Narrow", "GK DR DCR DCL DL MCR MC MCL AMCR AMCL STC"),
            ("4-2-2-2", "4-2-2-2 DM AM Narrow", "GK DR DCR DCL DL DMCR DMCL AMCR AMCL STCR STCL"),
            ("4-2-4", "4-2-4 DM Wide", "GK DR DCR DCL DL DMCR DMCL AMR AML STCR STCL"),
            ("4-5-1", "4-5-1", "GK DR DCR DCL DL MR MCR MC MCL ML STC"),
            ("3-5-2", "3-5-2 DM WB", "GK DCR DC DCL WBR WBL DMC MCR MCL STCR STCL"),
            ("3-4-3", "3-4-3 WB", "GK DCR DC DCL WBR WBL MCR MCL AMR AML STC"),
            ("3-4-3-wide", "3-4-3 Wide", "GK DCR DC DCL MR MCR MCL ML AMR AML STC"),
            ("3-4-1-2", "3-4-1-2", "GK DCR DC DCL MR MCR MCL ML AMC STCR STCL"),
            ("3-4-2-1", "3-4-2-1", "GK DCR DC DCL MR MCR MCL ML AMCR AMCL STC"),
            ("5-3-2", "5-3-2", "GK DR DCR DC DCL DL MCR MC MCL STCR STCL"),
            ("5-3-2-wb", "5-3-2 WB", "GK DCR DC DCL WBR WBL MCR MC MCL STCR STCL"),
            ("5-2-1-2", "5-2-1-2 WB", "GK DCR DC DCL WBR WBL MCR MCL AMC STCR STCL"),
            ("5-4-1", "5-4-1", "GK DR DCR DC DCL DL MR MCR MCL ML STC"),
        ]
        .iter()
        .map(|(id, name, spots)| formation(id, name, spots))
        .collect()
    })
}

/// The default formation (4-2-3-1).
pub fn default_formation() -> &'static Formation {
    &formations()[0]
}

/// The formation in `list` with exactly these spots, if any.
pub fn find_formation<'a>(spots: &[FormationSpot], list: &'a [Formation]) -> Option<&'a Formation> {
    let key = sort_spots(spots);
    list.iter().find(|f| f.spots == key)
}

/// Centre spots a line uses for 1, 2 or 3 players: one in the middle, a pair, then all three.
fn centre_spots(slot: PositionSlot) -> Option<[&'static [FormationSpot]; 3]> {
    use FormationSpot::*;
    Some(match slot {
        PositionSlot::DC => [&[DC], &[DCR, DCL], &[DCR, DC, DCL]],
        PositionSlot::DM => [&[DMC], &[DMCR, DMCL], &[DMCR, DMC, DMCL]],
        PositionSlot::MC => [&[MC], &[MCR, MCL], &[MCR, MC, MCL]],
        PositionSlot::AMC => [&[AMC], &[AMCR, AMCL], &[AMCR, AMC, AMCL]],
        PositionSlot::ST => [&[STC], &[STCR, STCL], &[STCR, STC, STCL]],
        _ => return None,
    })
}

/// The spot of the same name as a flank or keeper slot.
fn same_name_spot(slot: PositionSlot) -> Option<FormationSpot> {
    FormationSpot::parse(slot.as_str())
}

/// Spots for a line-up given only as export positions (settings saved before the tactics pitch), in
/// the same order, or None when they cannot be laid out (e.g. four centre-backs or two left-backs).
pub fn spots_for_slots(slots: &[PositionSlot]) -> Option<Vec<FormationSpot>> {
    let count = |s: PositionSlot| slots.iter().filter(|x| **x == s).count();
    let mut seen: Vec<(PositionSlot, usize)> = Vec::new();
    let mut out = Vec::with_capacity(slots.len());
    for &slot in slots {
        let i = match seen.iter_mut().find(|(s, _)| *s == slot) {
            Some(e) => {
                e.1 += 1;
                e.1 - 1
            }
            None => {
                seen.push((slot, 1));
                0
            }
        };
        let n = count(slot);
        match centre_spots(slot) {
            Some(centre) => {
                if n > 3 {
                    return None;
                }
                out.push(centre[n - 1][i]);
            }
            None => {
                if n > 1 {
                    return None;
                }
                out.push(same_name_spot(slot)?);
            }
        }
    }
    if is_valid_formation(&out) { Some(out) } else { None }
}
