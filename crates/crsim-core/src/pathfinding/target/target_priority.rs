//! Whether a candidate is one the owner prefers: only ever 0 or 1, ties settled by distance.

use super::reference_validator;
use super::selection_queries::SelectionQueries;
use super::targeting_state::TargetingState;
use crate::pathfinding::grid_entities::EntityRef;

pub const PREFERRED: i32 = 1;
pub const ORDINARY: i32 = 0;

pub fn priority(t: &TargetingState, candidate: EntityRef, queries: &impl SelectionQueries) -> i32 {
    if queries.grid(t.owner).entity_type != reference_validator::TYPE_CHARACTER {
        return ORDINARY;
    }
    let cfg = &t.config;
    let view = queries.view(candidate);
    if cfg.target_only_buildings {
        if view.building(queries) {
            return PREFERRED;
        }
        let candidate_config = view.config.as_ref();
        if view.presence_flag(queries) && candidate_config.is_some_and(|c| c.building_target) {
            return PREFERRED;
        }
    }
    if !cfg.ignore_targets_with_buff {
        return ORDINARY;
    }
    if !view.presence_flag(queries) {
        return ORDINARY;
    }
    if !cfg.deprioritize_targets_with_buff {
        return ORDINARY;
    }
    if !view.buff_component_present {
        return PREFERRED;
    }
    if queries.carries_deprioritizing_buff(candidate) {
        ORDINARY
    } else {
        PREFERRED
    }
}
