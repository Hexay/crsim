//! The world point the next displacement aims at: the centre of the route's last node, the
//! special waypoint near the reference, or the entity's own position.

use super::movement_chain::MovementChain;
use super::movement_config::MovementConfig;
use super::movement_globals::MovementGlobals;
use super::movement_queries::MovementQueries;
use super::movement_state::MovementState;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::math::fixed_math;

#[allow(clippy::too_many_arguments)]
pub fn select_waypoint<W, Q, N, R>(
    component: &MovementState,
    w: &W,
    owner: EntityRef,
    config: &MovementConfig,
    globals: &MovementGlobals,
    queries: &mut Q,
    chain: &mut MovementChain<'_, N, R>,
) -> [i32; 2]
where
    W: GridEntities + ?Sized,
    Q: MovementQueries + ?Sized,
{
    if config.flying_height > 0 && config.fly_direct_paths {
        chain.mark("reference_available");
        if queries.reference_available() != 0 {
            chain.mark("special_waypoint");
            let supplied = queries.special_waypoint(w);
            return [supplied[0], supplied[1]];
        }
    }
    let route = &component.route;
    if route.is_empty() {
        // A reference beyond range is headed for like a direct-path flyer's: a dash whose route a
        // pushback's end dropped goes on toward it this way.
        chain.mark("reference_available");
        if queries.reference_available() != 0 {
            chain.mark("reference_in_range");
            if (queries.reference_in_range(w) & 1) == 0 {
                chain.mark("special_waypoint");
                let supplied = queries.special_waypoint(w);
                return [supplied[0], supplied[1]];
            }
        }
        let o = w.grid(owner);
        return [o.x, o.y];
    }
    let node = route.last();
    let width = globals.width;
    let row = fixed_math::div_or_zero(node, width);
    let col = node - row * width;
    chain.mark("reference_available");
    let mut x = col * CELL_UNITS + CELL_UNITS / 2;
    if queries.reference_available() == 0 && globals.touchdown_restricted_side_movement {
        chain.mark("touchdown_mode");
        let o = w.grid(owner);
        if (queries.touchdown_mode_active() & 1) != 0 && o.state == states::MOVING {
            x = o.x;
        }
    }
    [x, row * CELL_UNITS + CELL_UNITS / 2]
}
