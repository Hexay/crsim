//! Picks the target a unit attacks among the entities around it: three early exits, one query,
//! one filtering and ranking pass (ties to the earlier candidate), then the fallbacks.

use super::attack_range;
use super::range_test;
use super::reference_setter;
use super::reference_validator;
use super::selection_queries::SelectionQueries;
use super::sight_range;
use super::target_priority;
use super::targeting_outcome::TargetingOutcome;
use super::targeting_state::TargetingState;
use crate::pathfinding::grid::pathfinding_globals;
use crate::pathfinding::index::spatial_index::SpatialIndex;

const STATE_DASHING: i32 = 3;
const STATE_JUMPING: i32 = 5;

pub fn select(
    t: &mut TargetingState,
    use_all: bool,
    buildings_only: bool,
    queries: &mut impl SelectionQueries,
    outcome: &mut TargetingOutcome,
) {
    if t.reference.is_some() && t.target_locking_buffs > 0 {
        return;
    }
    let owner = queries.grid(t.owner);
    let state = owner.state;
    if state == STATE_DASHING || state == STATE_JUMPING {
        return;
    }
    if (owner.flags & owner.flag_bits.lock_target()) != 0 {
        return;
    }

    let mut sight = sight_range::sight_range(t);
    if pathfinding_globals::ADD_CHARACTER_RANGE_TO_RADIUS {
        sight += t.config.collision_radius;
    }
    let minimum = attack_range::min_range(t);
    let building_extra = pathfinding_globals::EXTRA_SIGHT_RANGE_TO_BUILDING;
    let crown_extra = pathfinding_globals::EXTRA_SIGHT_RANGE_TO_CROWN_TOWERS;

    let candidates = if use_all {
        queries.all_candidates()
    } else {
        let owner = queries.grid(t.owner);
        let (x, y) = (owner.x, owner.y);
        queries.candidates(x, y, crown_extra.max(building_extra) + sight)
    };

    let mut best = None;
    let mut best_distance = i32::MAX;
    let mut best_priority = target_priority::ORDINARY;
    let mut best_hit_points = i32::MAX;

    let q = &*queries;
    let cfg = &t.config;
    for &candidate in &candidates {
        if !q.validate(t, Some(candidate), reference_validator::MODE_TAKE) {
            continue;
        }
        let view = q.view(candidate);
        let owner = q.grid(t.owner);
        if !view.alive(q) {
            continue;
        }
        if buildings_only && !view.building(q) {
            continue;
        }
        if view.hidden_countdown_ms > 0 {
            continue;
        }
        // The minimum range already holds the owner's radius; the test adds the candidate's.
        if minimum >= 1 && !range_test::range_test(candidate, owner.x, owner.y, 0, minimum, true, q)
        {
            continue;
        }
        let squared = range_test::squared_distance(owner.x, owner.y, view.x(q), view.y(q));
        let reduction = view.squared_distance_reduction(q);
        let mut reach = view.radius(q) + sight;
        let mut tower_like = false;
        if !cfg.is_building
            && let Some(candidate_config) = view.config.as_ref()
            && view.presence_flag(q)
            && candidate_config.sight_range_for_characters >= 1
        {
            reach = candidate_config.sight_range_for_characters.max(cfg.range);
            reach += view.radius(q);
            if cfg.dash_cooldown > 0 {
                reach = reach.max(cfg.dash_max_range);
                reach += view.radius(q);
            }
            tower_like = true;
        }
        let extra = if view.crown_tower(q) {
            crown_extra
        } else if view.building(q) {
            building_extra
        } else {
            0
        };
        let total = extra + reach;
        let reduced = (squared - reduction).max(0);
        if (reduced as u32) > (total.wrapping_mul(total) as u32) && !use_all {
            continue;
        }
        let clip = cfg.sight_clip;
        if !(clip < 1 || use_all || tower_like || owner.building) {
            let behind = (total - clip).max(0);
            let dy = view.y(q) - owner.y;
            if SpatialIndex::team(q, t.owner) == 0 {
                // The top side looks down the arena, so a candidate too far behind it is ignored.
                if dy < -behind {
                    continue;
                }
            } else if dy > behind {
                continue;
            }
        }
        let clip_side = cfg.sight_clip_side;
        if !(tower_like || use_all || clip_side < 1) {
            let sideways = (total - clip_side).max(0);
            if ((view.x(q) - owner.x).wrapping_abs() as u32) > (sideways as u32) {
                continue;
            }
        }
        let priority = target_priority::priority(t, candidate, q);
        if cfg.target_lowest_hp {
            let hit_points = if view.hit_points_present {
                view.hit_points
            } else {
                i32::MAX
            };
            if hit_points < best_hit_points {
                best_hit_points = hit_points;
                best = Some(candidate);
            }
            continue;
        }
        if priority > best_priority || (reduced < best_distance && priority >= best_priority) {
            best = Some(candidate);
            best_distance = reduced;
            best_priority = priority;
        }
    }
    queries.release_candidates(candidates);

    if best.is_some() {
        reference_setter::set_reference(t, best, false, true, false, queries, outcome);
        return;
    }
    let mut chosen = None;
    if t.reference.is_some()
        && t.movement_component_active
        && t.route_leads_away
        && pathfinding_globals::LOGIC_PATHFIND_BACKWARDS_TRY_KEEP_TARGET
        && queries.validate(t, t.reference, reference_validator::MODE_TAKE)
    {
        chosen = t.reference;
    }
    if chosen.is_none() {
        chosen = queries.default_target(t);
    }
    if queries.validate(t, chosen, reference_validator::MODE_TAKE) {
        reference_setter::set_reference(t, chosen, false, true, false, queries, outcome);
        return;
    }
    if queries.touchdown_mode() {
        reference_setter::set_reference(t, None, false, true, false, queries, outcome);
    }
}
