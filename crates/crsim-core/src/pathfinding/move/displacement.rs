//! One step of an entity toward a point: step clamp, facing, avoidance blend, averaged push, the
//! cell-edge clamp of the grid move, then the arrival test and the charge bookkeeping.

use super::charge_bookkeeping;
use super::grid_move;
use super::movement_chain::MovementChain;
use super::movement_config::MovementConfig;
use super::movement_globals::MovementGlobals;
use super::movement_queries::MovementQueries;
use super::movement_requests::MovementRequests;
use super::movement_state::MovementState;
use crate::pathfinding::grid::cell_grid::CellGrid;
use crate::pathfinding::grid::tile_map;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::math::fixed_math;

pub const MAX_STEP: i32 = 250;

const DIRECTION_SCALE: i32 = 256;

const REACHED_THRESHOLD: i32 = 1000;

const PUSH_CLAMP_LENGTH: i32 = 150;

const PUSH_CLAMP_SQUARED: i32 = 22501;

const RIVER_NUDGE: i32 = 256;

/// Returns the step size used, in game units.
#[allow(clippy::too_many_arguments)]
pub fn displace<W, Q, N, R>(
    component: &mut MovementState,
    w: &mut W,
    owner: EntityRef,
    grid: &CellGrid,
    config: &MovementConfig,
    globals: &MovementGlobals,
    queries: &mut Q,
    chain: &mut MovementChain<'_, N, R>,
    target_x: i32,
    target_y: i32,
    budget: i32,
    update_facing: i32,
    attack_flag: i32,
) -> i32
where
    W: GridEntities + ?Sized,
    Q: MovementQueries + ?Sized,
    R: MovementRequests<W>,
{
    let start_x = w.grid(owner).x;
    let start_y = w.grid(owner).y;
    let distance = fixed_math::guarded_distance(target_x - start_x, target_y - start_y);
    let safe_distance = distance.max(1);
    let step = budget.min(safe_distance).min(MAX_STEP);
    let delta_x = target_x - start_x;
    let delta_y = target_y - start_y;
    let scaled_x = fixed_math::div_or_zero(delta_x << 8, safe_distance) * step;
    let scaled_y = fixed_math::div_or_zero(delta_y << 8, safe_distance) * step;

    chain.mark("modifier_component");
    let mut skip_facing = false;
    if queries.has_modifier_component() {
        chain.mark("modifier_component");
        skip_facing = (queries.facing_update_suppressed() & 1) != 0;
    }
    if !skip_facing && component.pushback_in_flight == 0 && (update_facing & 1) != 0 {
        let o = w.grid_mut(owner);
        let old_dir_x = o.dir_x;
        let old_dir_y = o.dir_y;
        let mut facing = [delta_x, delta_y];
        if fixed_math::normalize(&mut facing, DIRECTION_SCALE) == 0 {
            o.dir_x = old_dir_x;
            o.dir_y = old_dir_y;
        } else {
            o.dir_x = facing[0];
            o.dir_y = facing[1];
        }
    }

    let mut ground_pushed = false;
    if component.push_count > 0 || component.avoidance_blend >= 1 {
        chain.mark("push_displacement_enabled");
        if (queries.push_displacement_enabled() & 1) != 0 {
            chain.mark("air");
            if (queries.air() & 1) == 0 {
                chain.mark("hovering");
                ground_pushed = (queries.hovering() & 1) == 0;
            }
        }
    }

    // Truncating division, not a shift: the proposal rounds toward zero on both axes.
    let mut proposal = [
        fixed_math::div_or_zero(scaled_x, DIRECTION_SCALE),
        fixed_math::div_or_zero(scaled_y, DIRECTION_SCALE),
    ];
    if component.avoidance_blend != 0 {
        let blend = component
            .avoidance_blend
            .clamp(-DIRECTION_SCALE, DIRECTION_SCALE);
        let forward = DIRECTION_SCALE - blend.wrapping_abs();
        // Arithmetic shifts, not divisions: a negative product rounds down here.
        component.set_work_vector(
            ((forward * proposal[0]) >> 8) + ((blend * proposal[1]) >> 8),
            ((forward * proposal[1]) >> 8) + ((-(proposal[0] * blend)) >> 8),
        );
        fixed_math::normalize(&mut component.work_vector, step);
        proposal[0] = component.work_vector[0];
        proposal[1] = component.work_vector[1];
    }

    let mut stuck = 0;
    if component.push_count >= 1 {
        let count = component.push_count;
        component.set_work_vector(
            fixed_math::div_or_zero(component.push_x, count),
            fixed_math::div_or_zero(component.push_y, count),
        );
        if component.push_unclamped == 0
            && fixed_math::guarded_sum_of_squares(
                component.work_vector[0],
                component.work_vector[1],
            ) >= PUSH_CLAMP_SQUARED
        {
            fixed_math::normalize(&mut component.work_vector, PUSH_CLAMP_LENGTH);
        }
        stuck = if component.push_stuck != 0 { 1 } else { 0 };
        proposal[0] += component.work_vector[0];
        proposal[1] += component.work_vector[1];
        component.clear_push();
    }

    if stuck == 0 && ground_pushed {
        let cell_x = fixed_math::div_or_zero(start_x, tile_map::CELL_UNITS);
        let cell_y = fixed_math::div_or_zero(start_y, tile_map::CELL_UNITS);
        let inside = cell_x >= 0 && cell_x < grid.width && cell_y >= 0 && cell_y < grid.height;
        stuck = if inside && (grid.water(cell_x, cell_y) & 1) == 0 {
            0
        } else {
            1
        };
    }
    if ground_pushed
        && start_x >= 0
        && start_y >= 0
        && start_x < grid.width * tile_map::CELL_UNITS
        && start_y < grid.height * tile_map::CELL_UNITS
        && (grid.water(
            start_x / tile_map::CELL_UNITS,
            start_y / tile_map::CELL_UNITS,
        ) & 1)
            != 0
    {
        let middle = grid.height * (tile_map::CELL_UNITS / 2);
        proposal[1] += if start_y >= middle {
            RIVER_NUDGE
        } else {
            -RIVER_NUDGE
        };
    }

    let mut position = [start_x, start_y];
    let view = queries.entity_view(w);
    grid_move::grid_move(
        grid,
        &mut position,
        proposal[0],
        proposal[1],
        Some(&view),
        stuck & 1,
    );
    let o = w.grid_mut(owner);
    o.x = position[0];
    o.y = position[1];

    let remaining_x = target_x - o.x;
    let remaining_y = target_y - o.y;
    // Truncating division, not a shift.
    let projection = fixed_math::div_or_zero(component.route_dir_x * remaining_x, DIRECTION_SCALE)
        + fixed_math::div_or_zero(component.route_dir_y * remaining_y, DIRECTION_SCALE);
    let mut threshold = REACHED_THRESHOLD;
    if globals.spawn_pathfind_reached_radius_from_speed {
        let state = o.state;
        if state == grid_entity_state::SPAWN_PATHFIND {
            threshold = config.spawn_pathfind_speed;
        } else if state == grid_entity_state::INGAME_PATHFIND {
            threshold = config.ingame_pathfind_speed;
        }
    }
    component.waypoint_reached = if projection <= threshold { 1 } else { 0 };

    if component.charge_progress == MovementState::CHARGE_INACTIVE {
        return step;
    }
    charge_bookkeeping::post_move(
        component,
        w,
        owner,
        config,
        queries,
        chain,
        step,
        attack_flag & 1,
    );
    step
}

pub fn mark_charging<W: GridEntities + ?Sized>(w: &mut W, owner: EntityRef) {
    let o = w.grid_mut(owner);
    o.pending_flags |= o.flag_bits.charging();
}
