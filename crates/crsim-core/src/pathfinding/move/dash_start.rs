//! Puts an entity into a dash toward a point: the single-cell route to the stand-off point, the
//! facing, the dashing state and the dashing flag.

use super::movement_config::MovementConfig;
use super::movement_state::MovementState;
use super::single_node_route;
use crate::pathfinding::grid::tile_map;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::state::state_setter::StateSetter;

/// `movement` is None when the entity has no movement component.
#[allow(clippy::too_many_arguments)]
pub fn start<W: GridEntities, S: StateSetter<W> + ?Sized>(
    w: &mut W,
    owner: EntityRef,
    movement: Option<&mut MovementState>,
    config: &MovementConfig,
    x: i32,
    y: i32,
    radius: i32,
    stops_in_range: i32,
    width: i32,
    height: i32,
    setter: &mut S,
) {
    {
        let o = w.grid(owner);
        if (o.flags & o.flag_bits.no_dash()) != 0 {
            return;
        }
    }
    if let Some(movement) = movement {
        let o = w.grid(owner);
        let mut back = [o.x - x, o.y - y];
        let reach = o.collision_radius + radius;
        if fixed_math::guarded_distance(back[0], back[1]) > reach {
            fixed_math::normalize(&mut back, reach);
        }
        let target_x = clamp(back[0] + x, width * tile_map::CELL_UNITS - 1);
        let target_y = clamp(back[1] + y, height * tile_map::CELL_UNITS - 1);
        single_node_route::set(
            movement,
            w,
            owner,
            config,
            target_x,
            target_y,
            stops_in_range & 1,
            width,
            height,
        );
    }
    let o = w.grid_mut(owner);
    if o.x != x && o.y != y {
        let mut facing = [x - o.x, y - o.y];
        fixed_math::normalize(&mut facing, MovementState::DIRECTION_SCALE);
        o.dir_x = facing[0];
        o.dir_y = facing[1];
    }
    setter.set_state(w, owner, grid_entity_state::DASHING);
    let o = w.grid_mut(owner);
    o.pending_flags |= o.flag_bits.dashing();
}

fn clamp(value: i32, top: i32) -> i32 {
    if value > 0 { value.min(top) } else { 0 }
}
