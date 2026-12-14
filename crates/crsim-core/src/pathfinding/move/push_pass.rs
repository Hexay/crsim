//! Sums the pushes a unit takes from its overlapping neighbours into its movement component:
//! away from each, by overlap capped at 300 and scaled by the mass ratio.

use super::contact_rule;
use super::movement_chain::MovementChain;
use super::movement_queries::MovementQueries;
use super::movement_state::MovementState;
use super::neighbour_query::NeighbourQuery;
use crate::pathfinding::grid::tile_map;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::index::spatial_index::NEUTRAL_SIDE;
use crate::pathfinding::math::fixed_math;

pub const QUERY_MARGIN: i32 = 20;

const STATIC_RADIUS_CLAMP: i32 = 500;

const MAX_OVERLAP: i32 = 300;

const EDGE_SEPARATION: i32 = 256;

/// The team a side plays for, as `SpatialIndex::team` reads it.
fn team_of(side: i32) -> i32 {
    if side == NEUTRAL_SIDE { 2 } else { side & 1 }
}

/// `others` is the neighbour query's answer in its order; the unit itself is skipped.
pub fn push_pass<W, Q, N, R>(
    component: &mut MovementState,
    w: &W,
    owner: EntityRef,
    others: &[EntityRef],
    queries: &mut Q,
    chain: &mut MovementChain<'_, N, R>,
) where
    W: GridEntities + ?Sized,
    Q: MovementQueries + ?Sized,
    N: NeighbourQuery,
{
    chain.mark("owner_radius");
    let o = w.grid(owner);
    let radius = o.collision_radius;
    if radius == 0 {
        return;
    }
    chain.mark("owner_collides");
    if (contact_rule::collides(w, owner) & 1) == 0 {
        return;
    }
    if (o.flags & o.flag_bits.disable_physical()) != 0 {
        return;
    }
    if (o.flags & o.flag_bits.avoidance_as_obstacle()) != 0 {
        return;
    }
    let owner_x = o.x;
    let owner_y = o.y;
    let owner_height = o.z_total();
    chain.mark("neighbour_query");
    chain.mark("owner_side");
    let team = team_of(o.side);
    if others.is_empty() {
        chain.mark("release");
        return;
    }
    let static_radius_term = radius.min(STATIC_RADIUS_CLAMP);
    let no_enemy_push = (o.flags & o.flag_bits.no_pushed_by_enemy()) != 0;
    let no_ally_push = (o.flags & o.flag_bits.no_pushed_by_ally()) != 0;
    let mut static_neighbours = 0;

    for &other in others {
        if other == owner {
            continue;
        }
        let e = w.grid(other);
        if (owner_height > 0) == (e.z_total() < 1) {
            continue;
        }
        chain.mark("neighbour_collides");
        if (contact_rule::collides(w, other) & 1) == 0 {
            continue;
        }
        if (e.flags & e.flag_bits.disable_physical()) != 0 {
            continue;
        }
        chain.mark("neighbour_alive");
        if !e.alive {
            continue;
        }
        chain.mark("neighbour_mass");
        let other_mass = e.mass;
        chain.mark("neighbour_side");
        // Gotcha: ally or enemy by team, not raw side.
        let mask = if team_of(e.side) != team {
            if no_enemy_push {
                continue;
            }
            e.flag_bits.no_pushed_by_enemy()
        } else {
            if no_ally_push {
                continue;
            }
            e.flag_bits.no_pushed_by_ally()
        };
        let mass_term = if (e.flags & mask) != 0 {
            -1
        } else {
            other_mass
        };
        // Static means without a movement component at all: a unit waiting to deploy is not static.
        let neighbour_moves = e.movement_component;
        let radius_term = if neighbour_moves {
            radius
        } else {
            static_radius_term
        };
        if !neighbour_moves {
            static_neighbours += 1;
        }
        chain.mark("neighbour_radius");
        let other_radius = e.collision_radius;
        let other_x = e.x;
        let other_y = e.y;
        chain.mark("touchdown_mode");
        if (queries.touchdown_mode_active() & 1) != 0
            && !neighbour_moves
            && queries.touchdown_edge_separate() != 0
        {
            let other_cell_x = fixed_math::div_or_zero(other_x, tile_map::CELL_UNITS);
            if other_cell_x == 0 {
                component.push_x += EDGE_SEPARATION;
                component.push_count += 1;
            }
            if other_cell_x == queries.grid_width() - 1 {
                component.push_x -= EDGE_SEPARATION;
                component.push_count += 1;
            }
        }
        let dx = owner_x - other_x;
        let mut dy = owner_y - other_y;
        let reach = other_radius + radius_term;
        if dx.wrapping_abs() > reach || dy.wrapping_abs() > reach {
            continue;
        }
        let mut squared = dx * dx + dy * dy;
        if squared == 0 {
            chain.mark("owner_side_zero");
            dy = if (queries.owner_side_zero() & 1) != 0 {
                -1
            } else {
                1
            };
            squared = 1;
        }
        if squared > reach * reach {
            continue;
        }
        let distance = fixed_math::isqrt(squared);
        let safe_distance = distance.max(1);
        chain.mark("owner_mass");
        let own_mass = o.mass;
        let mut magnitude = (reach - distance).clamp(0, MAX_OVERLAP);
        if mass_term != -1 {
            magnitude = fixed_math::div_or_zero(magnitude * mass_term, own_mass);
        }
        magnitude = magnitude.min(MAX_OVERLAP - 1) + 1;
        component.push_y += fixed_math::div_or_zero(magnitude * dy, safe_distance);
        component.push_count += 1;
        component.push_x += fixed_math::div_or_zero(magnitude * dx, safe_distance);
    }

    chain.mark("release");
    if static_neighbours > 0 {
        chain.mark("aligned_static_check");
        let extras = if owner_height > 0 { 0 } else { queries.aligned_static_extras(owner_x, owner_y) };        if (chain.aligned_static_neighbours(w, owner, extras) & 1) != 0 {
            let push_x = component.push_x;
            let push_y = component.push_y;
            if push_x != 0 && push_y != 0 {
                return;
            }
            if push_x != 0 {
                component.push_y = push_x;
            } else {
                component.push_x = push_y;
            }
        }
    }
}
