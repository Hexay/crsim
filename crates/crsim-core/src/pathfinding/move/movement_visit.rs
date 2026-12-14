//! One visit of an entity's movement component, the tick driver's entry point: attached placement,
//! morphing, the block countdown, the pushback visit, or route preparation and the follower.

use super::attached_parent::AttachedParent;
use super::charge_bookkeeping;
use super::movement_chain::MovementChain;
use super::movement_config::MovementConfig;
use super::movement_queries::MovementQueries;
use super::movement_requests::MovementRequests;
use super::movement_state::MovementState;
use super::neighbour_query::NeighbourQuery;
use crate::pathfinding::grid::route::Route;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::math::fixed_math;

pub const UNSET_POSITION: i32 = i32::MAX;

const PUSHBACK_DECAY: i32 = 25;

const FULL_TURN: i32 = 360;

const SINE_SCALE: i32 = 1024;

/// `config` is the visit's own (a rider's), which may differ from the chain's.
#[allow(clippy::too_many_arguments)]
pub fn movement_visit<W, Q, N, R>(
    component: &mut MovementState,
    w: &mut W,
    owner: EntityRef,
    parent: Option<&AttachedParent>,
    config: &MovementConfig,
    parent_config: Option<&MovementConfig>,
    queries: &mut Q,
    no_check_collisions: bool,
    chain: &mut MovementChain<'_, N, R>,
) where
    W: GridEntities,
    Q: MovementQueries + ?Sized,
    N: NeighbourQuery,
    R: MovementRequests<W>,
{
    if let Some(parent) = parent {
        let parent_config = parent_config.expect("an attached entity's parent config");
        attached_placement(w, owner, parent, config, parent_config, chain);
        return;
    }
    if w.grid(owner).state == grid_entity_state::MORPHING {
        return;
    }
    if component.block_countdown >= 1 {
        if component.pushback_budget >= 1 {
            chain.push_pass(component, w, owner, queries);
        }
        let (target_x, target_y, budget) = (
            component.target_x,
            component.target_y,
            component.pushback_budget,
        );
        chain.displace(
            component, w, owner, queries, target_x, target_y, budget, 0, 0,
        );
        component.block_countdown -= 1;
        if component.block_countdown == 0 {
            component.pushback_budget = 0;
        }
        return;
    }
    if component.pushback_in_flight != 0 {
        pushback_visit(
            component,
            w,
            owner,
            config,
            queries,
            no_check_collisions,
            chain,
        );
        // Game client 16.635.1 under its published global, 17.456 always: an entity whose
        // movement is disabled loses its charge after the flight's step, which keeps the charge
        // of an attack's own pushback, so a stun during an evolved Battle Ram's recoil takes its
        // charge at once.
        let globals = chain.globals();
        if globals.reset_charge_during_pushback_when_movement_disabled
            && component.charge_progress != MovementState::CHARGE_INACTIVE
            && movement_disabled(w, owner, queries)
        {
            charge_bookkeeping::reset_charge(component, config, queries, chain);
        }
        return;
    }
    chain.mark("route_query");
    if (queries.route_request() & 1) != 0 {
        chain.prepare_route(component, w, owner, queries);
    }
    chain.follow(component, w, owner, queries);
}

/// NO_MOVE / NO_MOVE_ALLOW_ATTRACT, or a row Speed of at least 1 its buffs scale to 0.
pub fn movement_disabled<W: GridEntities + ?Sized, Q: MovementQueries + ?Sized>(
    w: &W,
    owner: EntityRef,
    queries: &Q,
) -> bool {
    let o = w.grid(owner);
    let bits = o.flag_bits;
    if (o.flags & (bits.no_move() | bits.no_move_allow_attract())) != 0 {
        return true;
    }
    let speed = queries.row_speed();
    if speed < 1 || !queries.has_modifier_component() {
        return false;
    }
    queries.speed_through_modifiers(speed) == 0
}

pub fn attached_placement<W: GridEntities + ?Sized, N, R>(
    w: &mut W,
    owner: EntityRef,
    parent: &AttachedParent,
    config: &MovementConfig,
    parent_config: &MovementConfig,
    chain: &mut MovementChain<'_, N, R>,
) {
    let p = w.grid(parent.entity);
    let (parent_x, parent_y, parent_dir_x, parent_dir_y) = (p.x, p.y, p.dir_x, p.dir_y);
    let parent_heading = fixed_math::angle_of_vector(parent_dir_x, parent_dir_y);
    let share = fixed_math::div(parent.share_angle * config.spawn_max_angle, FULL_TURN);
    let base = parent_heading + config.spawn_angle_shift + share;
    let radius = parent_config.spawn_radius;
    let offset_x = fixed_math::div(fixed_math::sine1024(base + 270) * radius, SINE_SCALE);
    let offset_y = fixed_math::div(fixed_math::sine1024(base + 180) * radius, SINE_SCALE);
    set_position(
        w,
        owner,
        parent_x + offset_x,
        parent_y + offset_y,
        config.flying_height,
    );
    chain.mark("position_changed");
    let o = w.grid_mut(owner);
    if o.state != grid_entity_state::ATTACKING {
        o.dir_x = parent_dir_x;
        o.dir_y = parent_dir_y;
        return;
    }
    let limit = config.spawn_attach_max_rotation;
    if limit == 0 {
        return;
    }
    let parent_angle = fixed_math::angle_of_vector(parent_dir_x, parent_dir_y);
    let owner_angle = fixed_math::angle_of_vector(o.dir_x, o.dir_y);
    let distance = (owner_angle - parent_angle).wrapping_abs();
    let mut candidate = owner_angle;
    if (owner_angle - FULL_TURN - parent_angle).wrapping_abs() < distance {
        candidate = owner_angle - FULL_TURN;
    }
    if (owner_angle + FULL_TURN - parent_angle).wrapping_abs() < distance {
        candidate = owner_angle + FULL_TURN;
    }
    let delta = candidate - parent_angle;
    let sign = if delta >= 1 {
        1
    } else if delta < 0 {
        -1
    } else {
        0
    };
    let rotation = limit.min(distance);
    let heading = parent_angle + sign * rotation;
    o.dir_x = fixed_math::div(fixed_math::sine1024(heading + 90), 4);
    o.dir_y = fixed_math::div(fixed_math::sine1024(heading), 4);
}

/// Pushed, moved off an unusable cell, then displaced with a budget falling 25 a visit; the visit
/// whose budget falls below 0 ends the flight.
#[allow(clippy::too_many_arguments)]
pub fn pushback_visit<W, Q, N, R>(
    component: &mut MovementState,
    w: &mut W,
    owner: EntityRef,
    config: &MovementConfig,
    queries: &mut Q,
    no_check_collisions: bool,
    chain: &mut MovementChain<'_, N, R>,
) where
    W: GridEntities,
    Q: MovementQueries + ?Sized,
    N: NeighbourQuery,
    R: MovementRequests<W>,
{
    if !no_check_collisions && component.pushback_budget >= 1 {
        chain.push_pass(component, w, owner, queries);
        chain.mark("cell_test");
        let (x, y) = (w.grid(owner).x, w.grid(owner).y);
        if (queries.cell_test(x, y) & 1) != 0 {
            chain.mark("air");
            if (queries.air() & 1) == 0 {
                chain.mark("hovering");
                if (queries.hovering() & 1) == 0 {
                    chain.mark("relocate");
                    let packed = queries.relocate(x, y);
                    let z = w.grid(owner).z;
                    set_position(w, owner, packed & 0xffff, packed >> 16, z);
                }
            }
        }
    }
    component.pushback_budget -= PUSHBACK_DECAY;
    let budget = component.pushback_budget;
    let was_in_flight = component.pushback_in_flight;
    let (target_x, target_y, attack) = (
        component.target_x,
        component.target_y,
        component.attack_pushback,
    );
    chain.displace(
        component, w, owner, queries, target_x, target_y, budget, 1, attack,
    );
    component.pushback_in_flight = if budget >= 0 { 1 } else { 0 };
    if was_in_flight == 0 || budget >= 0 {
        return;
    }
    if component.attack_pushback != 0 {
        chain.mark("attack_pushback_end");
        if let Some(action) = config.attack_pushback_end_action.as_deref() {
            chain.mark(action);
        }
    }
    // The flight's end drops the route and its leads-away bit, so the next preparation searches
    // from where the pushback left the entity rather than walking back to the old waypoint.
    // Native-derived: a jump keeps its landing waypoint (17.456 J2/J3).
    let jumping = w.grid(owner).state == crate::pathfinding::grid_entity_state::JUMPING;
    if chain.globals().pushback_end_drops_route && !jumping {
        component.route = Route::new();
        component.route_leads_away = 0;
    }
}

/// Seeds the previous position too the first time the position is ever written.
pub fn set_position<W: GridEntities + ?Sized>(
    w: &mut W,
    entity: EntityRef,
    x: i32,
    y: i32,
    z: i32,
) {
    let e = w.grid_mut(entity);
    if e.x == UNSET_POSITION {
        e.prev_x = x;
        e.prev_y = y;
        e.prev_z = z;
    }
    e.x = x;
    e.y = y;
    e.z = z;
}
