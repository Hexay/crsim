//! Recomputes the route direction: entity to the centre of the next waypoint, scaled to 256; an
//! empty route clears it.

use super::movement_state::MovementState;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::math::fixed_math;

pub fn direction_init(
    component: &mut MovementState,
    w: &(impl GridEntities + ?Sized),
    owner: EntityRef,
    width: i32,
) {
    let route = &component.route;
    if route.size() < 1 {
        component.route_dir_x = 0;
        component.route_dir_y = 0;
        return;
    }
    let node = route.last();
    let row = fixed_math::div(node, width);
    let col = node - row * width;
    let o = w.grid(owner);
    let mut vector = [
        col * CELL_UNITS + CELL_UNITS / 2 - o.x,
        row * CELL_UNITS + CELL_UNITS / 2 - o.y,
    ];
    fixed_math::normalize(&mut vector, MovementState::DIRECTION_SCALE);
    component.route_dir_x = vector[0];
    component.route_dir_y = vector[1];
}
