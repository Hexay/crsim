//! The follower's jump visit (one step along the arc, height samples) and dash visit (substeps
//! toward the dash node, the constant-time height profile, the landing).

use super::{step, MIN_SPEED, SUBSTEP, TICK_MS};
use crate::pathfinding::grid::cell_grid::CellGrid;
use crate::pathfinding::grid::route::Route;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::r#move::movement_chain::MovementChain;
use crate::pathfinding::r#move::movement_config::MovementConfig;
use crate::pathfinding::r#move::movement_globals::MovementGlobals;
use crate::pathfinding::r#move::movement_queries::MovementQueries;
use crate::pathfinding::r#move::movement_requests::MovementRequests;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::r#move::neighbour_query::NeighbourQuery;
use crate::pathfinding::r#move::waypoint_selector::select_waypoint;

const JUMP_SAMPLES: i32 = 32;
const MIN_ARC_HEIGHT: i32 = 16;

/// Takes no sample on the visit that lands: the entity's height offset keeps the last sample until
/// its next pre-hook folds the lists in; the entity's own height is not written here.
#[allow(clippy::too_many_arguments)]
pub(super) fn jump_visit<W, Q, N, R>(
    component: &mut MovementState,
    w: &mut W,
    owner: EntityRef,
    config: &MovementConfig,
    globals: &MovementGlobals,
    queries: &mut Q,
    chain: &mut MovementChain<'_, N, R>,
    speed: i32,
) where
    W: GridEntities,
    Q: MovementQueries + ?Sized,
    N: NeighbourQuery,
    R: MovementRequests<W>,
{
    if speed == 0 {
        return;
    }
    let jump_height = config.jump_height;
    let waypoint = if globals.jump_owns_target {
        let node = component.jump_target;
        if node < 0 {
            chain.request_state(w, component, "set_state_moving", states::MOVING);
            return;
        }
        [
            (node % globals.width) * CELL_UNITS + CELL_UNITS / 2,
            (node / globals.width) * CELL_UNITS + CELL_UNITS / 2,
        ]
    } else {
        select_waypoint(component, w, owner, config, globals, queries, chain)
    };
    step(chain, component, w, owner, queries, waypoint, speed, 1, 0);
    let mut total = component.jump_total_distance;
    let o = w.grid(owner);
    if component.pushback_budget != 0 {
        let squared = fixed_math::guarded_sum_of_squares(o.x - waypoint[0], o.y - waypoint[1]);
        if squared > total * total {
            total = if squared == fixed_math::INT_MAX {
                fixed_math::SATURATED_DISTANCE
            } else {
                fixed_math::isqrt(squared)
            };
            component.jump_total_distance = total;
        }
    }
    let steps = fixed_math::div_or_zero(total, speed);
    let distance = fixed_math::guarded_distance(o.x - waypoint[0], o.y - waypoint[1]);
    let done = fixed_math::div_or_zero(distance, speed);
    let mut position = (done.min(steps - done) * 2).min(JUMP_SAMPLES);
    let z = o.z;
    if done <= 1 {
        // 17.456 Movement_follow 0x12ff0a4 lands with +0x18/+0x1f9 := 0 (native Q024131: no route step after).
        if globals.jump_owns_target {
            component.jump_target = -1;
            component.route = Route::new();
            component.route_leads_away = 0;
        }
        chain.request_state(w, component, "set_state_moving", states::MOVING);
        return;
    }
    position = position.max(0);
    let height = (position - ((position * position) >> 6)) * jump_height;
    if (height as u32) < (MIN_ARC_HEIGHT as u32) {
        return;
    }
    let sample = height >> 4;
    component.jump_heights.push(sample);
    component.jump_absolute_heights.push(z + sample);
}

/// At the end the route is emptied, the landing runs, and the entity stands on its stop point
/// (moved off water) at height 0; a constant-time dash loses 50 ms every visit.
#[allow(clippy::too_many_arguments)]
pub(super) fn dash_visit<W, Q, N, R>(
    component: &mut MovementState,
    w: &mut W,
    owner: EntityRef,
    config: &MovementConfig,
    globals: &MovementGlobals,
    grid: &CellGrid,
    queries: &mut Q,
    chain: &mut MovementChain<'_, N, R>,
    speed: i32,
) where
    W: GridEntities,
    Q: MovementQueries + ?Sized,
    N: NeighbourQuery,
    R: MovementRequests<W>,
{
    if speed == 0 {
        return;
    }
    chain.mark("reference_available");
    let has_reference = queries.reference_available() != 0;
    if speed >= MIN_SPEED {
        let mut substeps = fixed_math::div_or_zero(speed, SUBSTEP) + 1;
        // Unsigned comparison: a negative speed is kept as the divisor.
        let denominator = if (speed as u32) > 1 { speed } else { 1 };
        let mut remaining = speed;
        let constant_time = config.dash_constant_time;
        loop {
            let waypoint = select_waypoint(component, w, owner, config, globals, queries, chain);
            let next_remaining = remaining - SUBSTEP;
            let step_size = if speed > SUBSTEP - 1 {
                remaining.min(SUBSTEP)
            } else {
                remaining
            };
            chain.mark("facing_gate");
            let facing = queries.facing_gate(w, component) & 1;
            step(chain, component, w, owner, queries, waypoint, step_size, facing, 0);
            if constant_time >= 1 {
                component.waypoint_reached = if component.dash_time_ms < 1 { 1 } else { 0 };
            }
            let o = w.grid(owner);
            let mut x = o.x;
            let mut y = o.y;
            let mut z = o.z_total();
            let distance = fixed_math::guarded_distance(x - waypoint[0], y - waypoint[1]);
            let guard;
            if constant_time >= 1 {
                guard = fixed_math::div_or_zero(component.dash_time_ms, TICK_MS);
                z = dash_height(config.jump_height, constant_time, component.dash_time_ms);
            } else {
                guard = fixed_math::div_or_zero(distance, denominator);
            }
            let mut stop = false;
            if has_reference && component.dash_stops_in_range != 0 {
                chain.mark("targeting_active");
                if queries.targeting_active() {
                    chain.mark("targeting_active");
                    chain.mark("reference_in_range");
                    if (queries.reference_in_range(w) & 1) != 0 {
                        stop = true;
                    }
                }
            }
            if !stop && guard < 1 {
                stop = true;
            }
            if stop {
                component.route = Route::new();
                component.route_leads_away = 0;
                // The landing reads and may move the entity; the stop point taken above is written
                // back after it, relocated off water.
                chain.dash_landed(w, component);
                if x >= 0
                    && y >= 0
                    && x < grid.width * CELL_UNITS
                    && y < grid.height * CELL_UNITS
                    && (grid.water(x / CELL_UNITS, y / CELL_UNITS) & 1) != 0
                {
                    chain.mark("relocate");
                    let packed = queries.relocate(x, y);
                    x = packed & 0xffff;
                    y = packed >> 16;
                }
                let o = w.grid_mut(owner);
                o.x = x;
                o.y = y;
                o.z = 0;
                break;
            }
            let o = w.grid_mut(owner);
            o.x = x;
            o.y = y;
            o.z = z;
            remaining = next_remaining;
            substeps -= 1;
            if substeps == 0 {
                break;
            }
        }
    }
    if config.dash_constant_time >= 1 {
        component.dash_time_ms -= TICK_MS;
    }
}

/// The constant-time dash's height profile: up to two thirds, the peak, back to two thirds, down.
fn dash_height(peak: i32, constant_time: i32, dash_time_ms: i32) -> i32 {
    let two_thirds = fixed_math::div_or_zero(peak * 2, 3);
    let progress = constant_time - dash_time_ms;
    let quarter = fixed_math::div_or_zero(constant_time, 4);
    let half = constant_time / 2;
    let three_quarters = fixed_math::div_or_zero(constant_time * 3, 4);
    if progress - quarter < 0 {
        fixed_math::div_or_zero(progress * two_thirds, quarter)
    } else if progress - half < 0 {
        fixed_math::div_or_zero((progress - quarter) * (peak - two_thirds), half - quarter)
            + two_thirds
    } else if three_quarters - progress > 0 {
        fixed_math::div_or_zero((progress - half) * (two_thirds - peak), three_quarters - half)
            + peak
    } else if progress < constant_time {
        fixed_math::div_or_zero(
            (three_quarters - progress) * two_thirds,
            constant_time - three_quarters,
        ) + two_thirds
    } else {
        0
    }
}
