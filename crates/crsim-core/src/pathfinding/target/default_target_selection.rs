//! The target a unit walks toward when nothing nearer is worth attacking: from the seed (the
//! opposing king), rank that side's registered towers by x offset or by approximate distance.

use super::target_predicate::TargetPredicate;
use super::target_view::TargetViews;
use crate::pathfinding::grid::pathfinding_globals;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::math::fixed_math;

use super::default_selection_queries::DefaultSelectionQueries;

const NO_SCORE: i32 = i32::MAX;
const LANE_RESTRICTION_TIME_MS: i32 = 500;
const LANE_BONUS_AT_BACK_LINE: i32 = 1000;
const LANE_BONUS_IN_THE_FIELD: i32 = 125;
const BACK_LINE_BAND_CELLS: i32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub disable_path_lane_id: bool,
    pub princess_towers_always_default: bool,
    pub x_position_based_tower_targeting: bool,
    pub use_lane_id: bool,
}

impl Rules {
    pub const fn standard() -> Self {
        Rules {
            disable_path_lane_id: pathfinding_globals::DISABLE_PATH_LINEID,
            princess_towers_always_default:
                pathfinding_globals::LOGIC_PRINCESS_TOWERS_ALWAYS_AS_DEFAULT_TARGET,
            x_position_based_tower_targeting: pathfinding_globals::LOGIC_XPOS_BASED_TOWER_TARGETING,
            use_lane_id: pathfinding_globals::LOGIC_DEFAULT_TARGET_USE_LANE_ID,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ranking {
    pub selected: Option<EntityRef>,
    pub threshold: i32,
}

pub fn approx_distance(dx: i32, dy: i32) -> i32 {
    fixed_math::approx_distance(dx, dy)
}

/// A candidate that beats the threshold lowers it even when the validator refuses it.
#[allow(clippy::too_many_arguments)]
pub fn rank_candidates(
    unit_x: i32,
    unit_y: i32,
    unit_lane: i32,
    arena_height_cells: i32,
    candidates: &[EntityRef],
    incumbent: Option<EntityRef>,
    threshold: i32,
    use_lane_id: bool,
    require_matching_lane: bool,
    w: &impl GridEntities,
    validate: &mut impl TargetPredicate,
) -> Ranking {
    let mut selected = incumbent;
    let mut running = threshold;
    for &candidate in candidates {
        let entity = w.grid(candidate);
        let lane = entity.lane;
        let distance = approx_distance(entity.x - unit_x, entity.y - unit_y);
        let mut score = distance * distance;
        if use_lane_id {
            let unit_row = unit_y / 500;
            let mut bonus = 0;
            if unit_lane == lane {
                bonus = if unit_row < BACK_LINE_BAND_CELLS
                    || unit_row >= arena_height_cells - BACK_LINE_BAND_CELLS
                {
                    LANE_BONUS_AT_BACK_LINE
                } else {
                    LANE_BONUS_IN_THE_FIELD
                };
            }
            score -= bonus * (bonus + 2 * distance);
        }
        if require_matching_lane && unit_lane != lane {
            continue;
        }
        if score >= running {
            continue;
        }
        if validate.test(candidate) {
            selected = Some(candidate);
        }
        running = score;
    }
    Ranking {
        selected,
        threshold: running,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn select_default_target(
    unit_x: i32,
    unit_y: i32,
    unit_lane: i32,
    elapsed_ms: i32,
    arena_height_cells: i32,
    seed: Option<EntityRef>,
    candidates: &[EntityRef],
    rules: &Rules,
    queries: &DefaultSelectionQueries,
    w: &impl TargetViews,
    validate: &mut impl TargetPredicate,
) -> Option<EntityRef> {
    let initial_seed = seed;
    let mut current = seed;
    if queries.alternate_seed_active {
        let alternate = queries.alternate_seed;
        if current.is_some_and(|c| w.grid(c).alive) {
            if let Some(a) = alternate
                && w.grid(a).alive
                && (rules.disable_path_lane_id || w.grid(a).lane == unit_lane)
            {
                current = alternate;
            }
        } else if alternate.is_some_and(|a| w.grid(a).alive) {
            current = alternate;
        }
    }
    if current.is_some_and(|c| w.view(c).tower_flag(w)) && queries.suppress_tower_seed {
        current = None;
    }
    if queries.alternate_goal_mode && !queries.special_objects_active {
        return initial_seed;
    }
    if queries.special_objects_active {
        let mut threshold = seed_distance_score(current, unit_x, unit_y, w);
        for &object in &queries.special_objects {
            let entity = w.grid(object);
            if !entity.alive
                || entity.side == queries.unit_side
                || config_key_matches(object, queries.excluded_config_key.as_deref(), w)
            {
                continue;
            }
            let distance = approx_distance(entity.x - unit_x, entity.y - unit_y);
            let score = distance * distance;
            if score < threshold {
                current = Some(object);
                threshold = score;
            }
        }
        return current;
    }

    let expected = queries.expected_candidate_count();
    let size = candidates.len() as i32;
    if size != expected && !rules.princess_towers_always_default && queries.alternate_seed_active {
        return current;
    }
    let mut threshold = NO_SCORE;
    if !queries.suppress_tower_seed && !queries.plugin_override && current.is_some() {
        threshold = seed_distance_score(current, unit_x, unit_y, w);
    }
    if rules.x_position_based_tower_targeting {
        if candidates.is_empty() {
            return current;
        }
        let restrict_to_lane = !queries.suppress_tower_seed && !queries.plugin_override;
        let mut chosen = None;
        let mut smallest_dx = NO_SCORE;
        for &candidate in candidates {
            let same_lane = w.grid(candidate).lane == unit_lane;
            if restrict_to_lane && !same_lane {
                if elapsed_ms < LANE_RESTRICTION_TIME_MS {
                    continue;
                }
                if size == 1 {
                    continue;
                }
            }
            let dx = (w.grid(candidate).x - unit_x).wrapping_abs();
            if dx < smallest_dx {
                chosen = Some(candidate);
                smallest_dx = dx;
            }
        }
        if let Some(chosen) = chosen {
            let entity = w.grid(chosen);
            let distance = approx_distance(entity.x - unit_x, entity.y - unit_y);
            let score = distance * distance;
            if score < threshold && validate.test(chosen) {
                current = Some(chosen);
            }
        }
        return current;
    }
    let require_matching_lane = rules.princess_towers_always_default && size < expected;
    rank_candidates(
        unit_x,
        unit_y,
        unit_lane,
        arena_height_cells,
        candidates,
        current,
        threshold,
        rules.use_lane_id,
        require_matching_lane,
        w,
        validate,
    )
    .selected
}

fn seed_distance_score(
    seed: Option<EntityRef>,
    unit_x: i32,
    unit_y: i32,
    w: &impl GridEntities,
) -> i32 {
    let Some(seed) = seed else {
        return NO_SCORE;
    };
    fixed_math::squared_distance(unit_x, unit_y, w.grid(seed).x, w.grid(seed).y)
}

fn config_key_matches(candidate: EntityRef, key: Option<&str>, w: &impl TargetViews) -> bool {
    w.view(candidate)
        .config
        .as_ref()
        .and_then(|c| c.config_key.as_deref())
        .is_some_and(|k| Some(k) == key)
}
