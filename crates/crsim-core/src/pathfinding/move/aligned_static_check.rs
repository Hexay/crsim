//! Whether a unit stands in line with two static entities (no movement component, on its layer,
//! exactly on its x or y): the push pass's question after it counted a static neighbour.

use crate::pathfinding::grid_entities::{EntityRef, GridEntities};

pub const QUERY_RADIUS: i32 = 1000;

/// `extras`: matches among grid objects `listed` lacks (MovementQueries::aligned_static_extras).
pub fn answer<W: GridEntities + ?Sized>(w: &W, owner: EntityRef, listed: &[EntityRef], extras: i32) -> i32 {
    if extras >= 2 {
        return 1;
    }
    let o = w.grid(owner);
    let owner_height = o.z_total();
    let mut matches = extras;
    for &other in listed {
        if other == owner {
            continue;
        }
        let e = w.grid(other);
        if (owner_height > 0) == (e.z_total() < 1) {
            continue;
        }
        if e.movement_component {
            continue;
        }
        if e.x == o.x || e.y == o.y {
            if matches > 0 {
                return 1;
            }
            matches += 1;
        }
    }
    0
}
