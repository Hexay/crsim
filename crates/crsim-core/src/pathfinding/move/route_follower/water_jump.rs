//! The jump-enabled water crossing: the route becomes the first land node past the water (or the
//! goal), the jump's total distance is kept, and the jumping state is asked for.

use crate::pathfinding::grid::cell_grid::CellGrid;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::r#move::movement_chain::MovementChain;
use crate::pathfinding::r#move::movement_config::MovementConfig;
use crate::pathfinding::r#move::movement_globals::MovementGlobals;
use crate::pathfinding::r#move::movement_requests::MovementRequests;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::r#move::single_node_route;

pub(super) fn cross_water_by_jumping<W, N, R>(
    component: &mut MovementState,
    w: &mut W,
    owner: EntityRef,
    config: &MovementConfig,
    globals: &MovementGlobals,
    grid: &CellGrid,
    chain: &mut MovementChain<'_, N, R>,
) where
    W: GridEntities,
    R: MovementRequests<W>,
{
    let route = &component.route;
    let count = route.size();
    if count < 2 {
        return;
    }
    let width = globals.width;
    if !is_water_node(grid, width, route.get(count - 1)) {
        return;
    }
    let mut index = count - 2;
    while index > 0 && is_water_node(grid, width, route.get(index)) {
        index -= 1;
    }
    // A no-op, kept on purpose.
    if index == 0 && is_water_node(grid, width, route.get(0)) {
        index = 0;
    }
    let node = route.get(index);
    let target_x = (node % width) * CELL_UNITS + CELL_UNITS / 2;
    let target_y = (node / width) * CELL_UNITS + CELL_UNITS / 2;
    chain.mark("set_jump_target");
    single_node_route::set(
        component,
        w,
        owner,
        config,
        target_x,
        target_y,
        1,
        grid.width,
        grid.height,
    );
    component.jump_target = node;
    let o = w.grid(owner);
    let squared = fixed_math::guarded_sum_of_squares(target_x - o.x, target_y - o.y);
    component.jump_total_distance = if squared == fixed_math::INT_MAX {
        fixed_math::SATURATED_DISTANCE
    } else {
        fixed_math::isqrt(squared)
    };
    chain.request_state(w, component, "set_state_jumping", states::JUMPING);
}

fn is_water_node(grid: &CellGrid, width: i32, node: i32) -> bool {
    (grid.water(node % width, node / width) & 1) != 0
}
