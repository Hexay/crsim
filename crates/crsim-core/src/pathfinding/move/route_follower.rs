//! Spends one visit's movement budget: the shared head (no-move drop, avoidance, blend decay,
//! push, budget), then the jump, the dash, or the ordinary route walk.
//! split: route_follower/arc_visits.rs holds the jump and dash visits, route_follower/water_jump.rs
//! the jump-enabled water crossing.

mod arc_visits;
mod water_jump;

use super::movement_chain::MovementChain;
use super::movement_config::MovementConfig;
use super::movement_globals::MovementGlobals;
use super::movement_queries::MovementQueries;
use super::movement_requests::MovementRequests;
use super::movement_state::MovementState;
use super::neighbour_query::NeighbourQuery;
use super::waypoint_selector::select_waypoint;
use crate::pathfinding::grid::cell_grid::CellGrid;
use crate::pathfinding::grid::route::Route;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::math::fixed_math;

const SUBSTEP: i32 = 250;
const MIN_SPEED: i32 = -249;
const TICK_MS: i32 = 50;
const BLEND_DECAY: i32 = 10;

/// libg Movement_follow (0x12ff0a4): the blend steps 10 toward 0 after the avoidance pass.
pub fn decay_blend(component: &mut MovementState) {
    let blend = component.avoidance_blend;
    component.avoidance_blend = if blend >= 1 {
        blend.max(BLEND_DECAY) - BLEND_DECAY
    } else {
        blend.min(-BLEND_DECAY) + BLEND_DECAY
    };
}

#[allow(clippy::too_many_arguments)]
pub fn follow<W, Q, N, R>(
    component: &mut MovementState,
    w: &mut W,
    owner: EntityRef,
    config: &MovementConfig,
    globals: &MovementGlobals,
    grid: &CellGrid,
    queries: &mut Q,
    chain: &mut MovementChain<'_, N, R>,
) where
    W: GridEntities,
    Q: MovementQueries + ?Sized,
    N: NeighbourQuery,
    R: MovementRequests<W>,
{
    let flags = w.grid(owner).flags;
    let bits = w.grid(owner).flag_bits;
    if (flags & (bits.no_move() | bits.no_move_allow_attract())) != 0 {
        if component.charge_progress != MovementState::CHARGE_INACTIVE {
            if config.charge_range == 0 {
                chain.mark("modifier_component");
                if queries.has_modifier_component() && queries.charge_range_from_modifiers() != 0 {
                    component.charge_progress = 0;
                } else {
                    component.charge_progress = MovementState::CHARGE_INACTIVE;
                }
            } else {
                component.charge_progress = 0;
            }
            clear_charge_strike(queries, chain);
        }
        component.route = Route::new();
        component.route_leads_away = 0;
        let state = w.grid(owner).state;
        if state == states::MOVING
            || state == states::DASHING
            || state == states::JUMPING
            || state == states::ROUTE_FOLLOWING_ALTERNATE
        {
            chain.request_state(w, component, "set_state_standing", states::STANDING);
        }
        if (flags & bits.no_move()) != 0 {
            return;
        }
    }

    chain.mark("avoidance_gate");
    if (queries.avoidance_gate(w, component) & 1) != 0 {
        chain.avoidance(component, w, owner, queries);
    }
    decay_blend(component);
    chain.mark("push_gate");
    if (queries.push_gate(w, component) & 1) != 0 {
        chain.push_pass(component, w, owner, queries);
    }
    chain.mark("speed_budget");
    let speed = queries.speed_budget(w, component);
    let state = w.grid(owner).state;

    if state == states::JUMPING {
        arc_visits::jump_visit(component, w, owner, config, globals, queries, chain, speed);
        return;
    }
    if state == states::DASHING {
        arc_visits::dash_visit(component, w, owner, config, globals, grid, queries, chain, speed);
        return;
    }

    component.move_time_ms_copy = component.move_time_ms;
    if speed >= 1 {
        chain.mark("modifier_component");
        let increment = if queries.has_modifier_component() {
            chain.mark("scaled_time_step");
            fixed_math::div_or_zero(queries.scaled_time_step(), 2)
        } else {
            TICK_MS
        };
        component.move_time_ms += increment;
        let limit = config.stop_movement_after_ms;
        if limit >= 1 && component.move_time_ms > limit {
            let wait = config.wait_ms;
            if component.move_time_ms - (limit + wait) < 0 {
                if component.route.is_empty() {
                    tail_displace(component, w, owner, config, globals, queries, chain, 0);
                    return;
                }
                substep_loop(component, w, owner, config, globals, grid, queries, chain, 0, 0);
                return;
            }
            component.move_time_ms -= limit + wait;
            component.move_time_ms_copy = component.move_time_ms;
        }
    }
    if component.route.is_empty() {
        tail_displace(component, w, owner, config, globals, queries, chain, speed);
        return;
    }
    if speed < MIN_SPEED {
        // Unreachable in the standard game: no budget is this negative.
        return;
    }
    let substep_limit = fixed_math::div_or_zero(speed, SUBSTEP);
    substep_loop(
        component,
        w,
        owner,
        config,
        globals,
        grid,
        queries,
        chain,
        speed,
        substep_limit,
    );
}

/// For an empty route the selector answers the entity's own position.
#[allow(clippy::too_many_arguments)]
pub(crate) fn tail_displace<W, Q, N, R>(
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
    let waypoint = select_waypoint(component, w, owner, config, globals, queries, chain);
    component.set_work_vector(waypoint[0], waypoint[1]);
    chain.mark("facing_gate");
    let facing = queries.facing_gate(w, component) & 1;
    step(chain, component, w, owner, queries, waypoint, speed, facing, 0);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn substep_loop<W, Q, N, R>(
    component: &mut MovementState,
    w: &mut W,
    owner: EntityRef,
    config: &MovementConfig,
    globals: &MovementGlobals,
    grid: &CellGrid,
    queries: &mut Q,
    chain: &mut MovementChain<'_, N, R>,
    speed: i32,
    substep_limit: i32,
) where
    W: GridEntities,
    Q: MovementQueries + ?Sized,
    N: NeighbourQuery,
    R: MovementRequests<W>,
{
    let mut iteration = 0;
    let mut remaining = speed;
    loop {
        let waypoint = select_waypoint(component, w, owner, config, globals, queries, chain);
        component.set_work_vector(waypoint[0], waypoint[1]);
        let next_remaining = remaining - SUBSTEP;
        let step_size = if speed > SUBSTEP - 1 {
            remaining.min(SUBSTEP)
        } else {
            remaining
        };
        chain.mark("facing_gate");
        let facing = queries.facing_gate(w, component) & 1;
        step(chain, component, w, owner, queries, waypoint, step_size, facing, 0);
        if component.waypoint_reached != 0 {
            component.route.pop();
            chain.direction_init(component, w, owner);
            if config.jump_enabled {
                water_jump::cross_water_by_jumping(
                    component, w, owner, config, globals, grid, chain,
                );
            }
        }
        if iteration < substep_limit && !component.route.is_empty() {
            iteration += 1;
            remaining = next_remaining;
            continue;
        }
        return;
    }
}

#[allow(clippy::too_many_arguments)]
fn step<W, Q, N, R>(
    chain: &mut MovementChain<'_, N, R>,
    component: &mut MovementState,
    w: &mut W,
    owner: EntityRef,
    queries: &mut Q,
    waypoint: [i32; 2],
    budget: i32,
    update_facing: i32,
    attack_flag: i32,
) where
    W: GridEntities,
    Q: MovementQueries + ?Sized,
    N: NeighbourQuery,
    R: MovementRequests<W>,
{
    let outcome = chain.displace(
        component,
        w,
        owner,
        queries,
        waypoint[0],
        waypoint[1],
        budget,
        update_facing,
        attack_flag,
    );
    let o = w.grid_mut(owner);
    o.x = outcome.x;
    o.y = outcome.y;
    component.waypoint_reached = outcome.reached;
}

fn clear_charge_strike<Q, N, R>(queries: &mut Q, chain: &mut MovementChain<'_, N, R>)
where
    Q: MovementQueries + ?Sized,
{
    chain.mark("movement_byte");
    if queries.targeting_slot_zero() {
        queries.set_charge_strike(false);
    }
}
