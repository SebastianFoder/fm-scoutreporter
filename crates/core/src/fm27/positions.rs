//! FM position strings to CA-cost position groups (port of fm27/positions.ts).

use crate::fm27::ca_costs::PositionGroup;
use crate::position_slots::for_each_position_token;

/// Turn an FM position string such as "D/WB (R), DM, M (C)" or "AM (RLC), ST (C)" into the FM27
/// CA-cost position groups it covers, in the order FM lists them.
pub fn parse_position_groups(position: &str) -> Vec<PositionGroup> {
    use PositionGroup::*;
    let mut out: Vec<PositionGroup> = Vec::with_capacity(4);
    let mut add = |g: PositionGroup| {
        if !out.contains(&g) {
            out.push(g);
        }
    };
    for_each_position_token(position, |roles, sides| {
        let central = sides.is_empty() || sides.contains('C');
        let wide = sides.contains('R') || sides.contains('L');
        for role in roles.split('/').filter(|r| !r.is_empty()) {
            match role {
                "GK" => add(GK),
                "D" => {
                    if central {
                        add(CB);
                    }
                    if wide {
                        add(FB);
                    }
                }
                "WB" => add(WB),
                "DM" => add(DM),
                "M" => {
                    if central {
                        add(CM);
                    }
                    if wide {
                        add(WM);
                    }
                }
                "AM" => {
                    if central {
                        add(AMC);
                    }
                    if wide {
                        add(AMW);
                    }
                }
                "ST" => add(ST),
                _ => {}
            }
        }
    });
    out
}
