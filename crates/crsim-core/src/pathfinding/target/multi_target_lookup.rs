//! Finds the extra targets of a hit that reaches several: the selector's loop cut down, over a
//! query of its own (king towers not moved last), with exclusions of its own.

use super::attack_range;
use super::range_test;
use super::reference_validator;
use super::selection_queries::SelectionQueries;
use super::sight_range;
use super::target_priority;
use super::targeting_state::TargetingState;
use crate::pathfinding::grid::pathfinding_globals;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::index::spatial_index::SpatialIndex;

pub(crate) const REMEMBERED_PRIORITY: i32 = 1000;

/// `MultiTargetLookup.Queries`.
pub trait Queries: SelectionQueries {
    fn lookup_candidates(&mut self, x: i32, y: i32, radius: i32) -> Vec<EntityRef>;
}

pub fn lookup(t: &TargetingState, index: i32, queries: &mut impl Queries) -> Option<EntityRef> {
    let cfg = &t.config;
    let owner_x = queries.grid(t.owner).x;
    let owner_y = queries.grid(t.owner).y;
    let mut sight = sight_range::sight_range(t);
    if pathfinding_globals::ADD_CHARACTER_RANGE_TO_RADIUS {
        sight += cfg.collision_radius;
    }
    // The row's own minimum range, read raw: no sequence step and no radius added.
    let minimum = cfg.minimum_range;
    let building_extra = pathfinding_globals::EXTRA_SIGHT_RANGE_TO_BUILDING;
    let crown_extra = pathfinding_globals::EXTRA_SIGHT_RANGE_TO_CROWN_TOWERS;
    let candidates =
        queries.lookup_candidates(owner_x, owner_y, sight + crown_extra.max(building_extra));

    let remembers = cfg.remembers_targets_at(t.attack_sequence_index);
    let mut best = None;
    let mut best_priority = target_priority::ORDINARY;
    let mut best_distance = i32::MAX;
    for &candidate in &candidates {
        // The recursion makes its own query for every candidate, as the game does.
        if index > 0 && lookup(t, index - 1, queries) == Some(candidate) {
            continue;
        }
        if Some(candidate) == t.reference {
            continue;
        }
        let q = &*queries;
        if !q.validate(t, Some(candidate), reference_validator::MODE_TAKE) {
            continue;
        }
        let view = q.view(candidate);
        if view.hidden_countdown_ms > 0 {
            continue;
        }
        let squared = range_test::squared_distance(owner_x, owner_y, view.x(q), view.y(q));
        if minimum >= 1 {
            let mut floor = minimum * minimum;
            if pathfinding_globals::ADD_CHARACTER_RANGE_TO_RADIUS {
                // The candidate's radius is taken off, where the selector's range test adds it.
                let edge = cfg.collision_radius + minimum - view.radius(q);
                floor = edge * edge;
            }
            if squared < floor {
                continue;
            }
        }
        let mut priority = target_priority::priority(t, candidate, q);
        if remembers && t.remembered_target_ids.contains(&view.id(q)) {
            priority += REMEMBERED_PRIORITY;
        }
        let extra = if view.crown_tower(q) {
            crown_extra
        } else if view.building(q) {
            building_extra
        } else {
            0
        };
        let reach = view.radius(q) + sight + extra;
        if squared > reach * reach {
            continue;
        }
        let owner = q.grid(t.owner);
        let clip = cfg.sight_clip;
        if clip >= 1 && !owner.building {
            let behind = (reach - clip).max(0);
            let dy = view.y(q) - owner_y;
            if SpatialIndex::team(q, t.owner) == 0 {
                if dy < -behind {
                    continue;
                }
            } else if dy > behind {
                continue;
            }
        }
        // The side clip applies whatever the owner.
        let clip_side = cfg.sight_clip_side;
        if clip_side >= 1 {
            let sideways = (reach - clip_side).max(0);
            if ((view.x(q) - owner_x).wrapping_abs() as u32) > (sideways as u32) {
                continue;
            }
        }
        if priority > best_priority || (squared < best_distance && priority >= best_priority) {
            best = Some(candidate);
            best_priority = priority;
            best_distance = squared;
        }
    }
    queries.release_candidates(candidates);
    let best = best?;
    if !queries.validate(t, Some(best), reference_validator::MODE_TAKE) {
        return None;
    }
    // The range is the one the owner's reference gives, not the pick's.
    if range_test::range_test(
        best,
        owner_x,
        owner_y,
        attack_range::attack_range(t, queries),
        attack_range::min_range(t),
        false,
        queries,
    ) {
        Some(best)
    } else {
        None
    }
}
