//! Steers a unit sideways around what stands one facing vector ahead (the avoidance blend), and
//! drops a next waypoint an obstacle's collision circle covers.

use super::movement_chain::MovementChain;
use super::movement_queries::MovementQueries;
use super::movement_state::MovementState;
use crate::pathfinding::grid::tile_map;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::math::fixed_math;

pub const QUERY_RADIUS_CLAMP: i32 = 500;

const INITIAL_BLEND: i32 = 200;

const BLEND_STEP: i32 = 20;

/// `others` is the neighbour query's answer in its order; the unit itself is skipped.
pub fn avoidance<W, Q, N, R>(
    component: &mut MovementState,
    w: &W,
    owner: EntityRef,
    others: &[EntityRef],
    queries: &mut Q,
    chain: &mut MovementChain<'_, N, R>,
) where
    W: GridEntities + ?Sized,
    Q: MovementQueries + ?Sized,
{
    let o = w.grid(owner);
    let flags = o.flags;
    let bits = o.flag_bits;
    if (flags & bits.disable_physical()) != 0 || (flags & bits.avoidance_as_obstacle()) != 0 {
        return;
    }
    let dir_x = o.dir_x;
    let dir_y = o.dir_y;
    // Never negative, so this never stops the pass; kept for the order of the reads around it.
    if fixed_math::guarded_sum_of_squares(dir_x, dir_y) < 0 {
        return;
    }
    let owner_x = o.x;
    let owner_y = o.y;
    chain.mark("owner_radius");
    chain.mark("owner_mass");
    let owner_mass = o.mass;
    let owner_height = o.z_total();
    chain.mark("neighbour_query");

    let mut last_obstacle_side = 1;
    let mut obstacles = 0;
    let mut blockers = 0;
    let mut blocker_side = 1;

    for &other in others {
        if other == owner {
            continue;
        }
        let e = w.grid(other);
        if (owner_height > 0) == (e.z_total() < 1) {
            continue;
        }
        chain.mark("neighbour_contact");
        if (queries.neighbour_accepts_contact(w, other) & 1) == 0 {
            continue;
        }
        if (e.flags & e.flag_bits.disable_physical()) != 0 {
            continue;
        }
        // The cross and dot products wrap in i32 on purpose.
        let cross = dir_x
            .wrapping_mul(owner_y.wrapping_sub(e.y))
            .wrapping_add(dir_y.wrapping_mul(e.x.wrapping_sub(owner_x)));

        let moving = e.movement_active && (e.flags & e.flag_bits.avoidance_as_obstacle()) == 0;
        if moving {
            let mut dot = e
                .dir_x
                .wrapping_mul(dir_x)
                .wrapping_add(e.dir_y.wrapping_mul(dir_y));
            chain.mark("neighbour_state_override");
            if (e.targetable & 1) != 0 {
                let state = e.state;
                if state == grid_entity_state::CLONE_SETUP
                    || state == grid_entity_state::STANDING
                    || state == grid_entity_state::ATTACKING
                    || state == grid_entity_state::CASTING
                {
                    dot = 0;
                }
                chain.mark("neighbour_targeting");
                if queries.neighbour_special_load_pending(other) != 0 {
                    dot = 0;
                }
            }
            if component.charge_progress >= MovementState::CHARGE_COMPLETE {
                chain.mark("neighbour_mass");
                if owner_mass > e.mass {
                    continue;
                }
            }
            if dot > 0 {
                continue;
            }
            blockers += 1;
            let other_blend = queries.neighbour_avoidance_blend(other);
            blocker_side = if other_blend != 0 {
                if other_blend > 0 { 1 } else { 0 }
            } else if cross < 0 {
                1
            } else {
                0
            };
            continue;
        }

        let route = &mut component.route;
        if route.size() >= 2 {
            let node = route.last();
            let width = queries.grid_width();
            let row = fixed_math::div(node, width);
            let waypoint_x = (node - row * width) * tile_map::CELL_UNITS + tile_map::CELL_UNITS / 2;
            let waypoint_y = row * tile_map::CELL_UNITS + tile_map::CELL_UNITS / 2;
            let squared = fixed_math::guarded_sum_of_squares(waypoint_x - e.x, waypoint_y - e.y);
            chain.mark("neighbour_radius");
            let other_radius = e.collision_radius;
            if squared < other_radius * other_radius {
                route.pop();
            }
        }
        obstacles += 1;
        last_obstacle_side = if cross < 0 { 1 } else { 0 };
    }

    let chosen_side = if obstacles > 0 {
        last_obstacle_side
    } else {
        blocker_side
    };
    if obstacles + blockers <= 0 {
        chain.mark("release");
        return;
    }
    let mut blend = component.avoidance_blend;
    if blend == 0 {
        component.avoidance_blend = if (chosen_side & 1) != 0 {
            INITIAL_BLEND
        } else {
            -INITIAL_BLEND
        };
    } else if obstacles >= 1 {
        blend += if (last_obstacle_side & 1) != 0 {
            BLEND_STEP
        } else {
            -BLEND_STEP
        };
        blend = blend.min(INITIAL_BLEND);
        component.avoidance_blend = blend.max(-INITIAL_BLEND);
    }
    chain.mark("release");
}
