//! Picks the destination (explicit, the endpoint near the reference, or a game mode's) and makes
//! sure the unit holds a route there: reused, replanned, or a single node for a non-walker.

use super::movement_chain::MovementChain;
use super::movement_globals::MovementGlobals;
use super::movement_queries::MovementQueries;
use super::movement_state::MovementState;
use super::reference_point::ReferencePoint;
use super::route_retention;
use crate::pathfinding::grid::cell_grid::CellGrid;
use crate::pathfinding::grid::route::Route;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::math::fixed_math;

#[allow(clippy::too_many_arguments)]
pub fn prepare_route<W, Q, N, R>(
    component: &mut MovementState,
    w: &mut W,
    owner: EntityRef,
    grid: &CellGrid,
    globals: &MovementGlobals,
    reference: Option<&ReferencePoint>,
    queries: &mut Q,
    chain: &mut MovementChain<'_, N, R>,
) where
    W: GridEntities + ?Sized,
    Q: MovementQueries + ?Sized,
{
    // A jump keeps its landing node (a taunt mid-jump).
    if w.grid(owner).state == crate::pathfinding::grid_entity_state::JUMPING {
        return;
    }
    let width = grid.width;
    let goal_col;
    let goal_row;
    let explicit_x = component.explicit_x;
    let explicit_y = component.explicit_y;
    if explicit_x >= 0 && explicit_y >= 0 {
        goal_col = explicit_x / CELL_UNITS;
        goal_row = explicit_y / CELL_UNITS;
    } else if let Some(reference) = reference {
        chain.mark("endpoint");
        let radius = queries.attack_range(w);
        let packed = queries.endpoint(w, reference.x / CELL_UNITS, reference.y / CELL_UNITS, radius);
        if packed < 0 {
            // Game units, not cells, as the goal: what the standard game does here.
            goal_col = reference.x;
            goal_row = reference.y;
        } else {
            goal_col = packed >> 16;
            goal_row = packed & 0xffff;
        }
    } else {
        chain.mark("game_mode_goal");
        let packed = queries.game_mode_goal();
        if packed < 0 {
            return;
        }
        goal_col = packed >> 16;
        goal_row = packed & 0xffff;
    }

    let overlay_changed = if globals.friendly_only_occlusions {
        chain.mark("owner_side");
        let side = queries.owner_side();
        // 2v2 sides 2, 3 read their team's flags (world_entity::team).
        let side = if side == 2 || side == 3 { side - 2 } else { side };
        // Unsigned comparison: a side outside 0..1 reads as unchanged.
        (side as u32) <= 1 && grid.change_flags[side as usize] != 0
    } else {
        grid.change_flags[0] != 0 || grid.change_flags[1] != 0
    };
    chain.mark("ground");
    let ground = queries.ground() & 1;

    let mut goal_changed = true;
    if component.route.size() >= 1 {
        let goal_node = component.route.get(0);
        if goal_col == goal_node % width && goal_row == goal_node / width {
            if !(overlay_changed && ground != 0) {
                return;
            }
            goal_changed = false;
        }
    }
    component.route_leads_away = 0;
    if ground == 0 {
        component.route = Route::of(&[goal_row * width + goal_col]);
        chain.direction_init(component, w, owner);
        return;
    }

    let compare = !goal_changed && globals.same_path_epsilon >= 1;
    let saved = if compare {
        component.route.copy()
    } else {
        Route::new()
    };
    let o = w.grid(owner);
    let start_col = fixed_math::div(o.x, CELL_UNITS);
    let start_row = fixed_math::div(o.y, CELL_UNITS);
    chain.mark("search");
    let found = queries.search(w, start_col, start_row, goal_col, goal_row, 1);
    chain.mark("search_notify");
    chain.mark("search_stats");
    queries.search_counter();

    // The comparison starts below every valid node id, so a leading -1 is dropped too.
    let mut deduplicated = Route::with_capacity(found.size().max(1));
    let mut previous = -1;
    for index in 0..found.size() {
        let node = found.get(index);
        if node == previous {
            continue;
        }
        previous = node;
        deduplicated.add(node);
    }
    component.route = deduplicated;
    if saved.size() > 0
        && !route_retention::overlay_change_affects_routes(
            &grid.current,
            &grid.previous,
            &saved,
            &component.route,
        )
    {
        component.route = saved;
    }
    if reference.is_some() {
        chain.mark("farther");
        component.route_leads_away = queries.farther(w, component) & 1;
    }
    if component.route.size() >= 1 {
        chain.direction_init(component, w, owner);
    }
}
