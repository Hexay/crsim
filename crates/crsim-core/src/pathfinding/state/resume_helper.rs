//! What an entity does once whatever held it ends: move if it may route, stand if it has hit
//! points, otherwise (unless exempt) ask to be removed.

use std::borrow::Cow;

use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::state::state_queries::StateQueries;
use crate::pathfinding::state::state_setter::StateSetter;
use crate::pathfinding::state::state_visit_config::StateVisitConfig;

/// The state visit's call trace; the names are static, so no allocation.
pub type StateCalls = Vec<Cow<'static, str>>;

pub fn resume<W: GridEntities + ?Sized>(
    w: &mut W,
    entity: EntityRef,
    config: &StateVisitConfig,
    queries: &StateQueries,
    chain: &mut StateCalls,
    setter: &mut impl StateSetter<W>,
) {
    resume_with(w, entity, config, queries, chain, |w, e, s| setter.set_state(w, e, s));
}

/// `resume` with the state change as `set` (the state visit's hands its held components in).
pub fn resume_with<W: GridEntities + ?Sized>(
    w: &mut W,
    entity: EntityRef,
    config: &StateVisitConfig,
    queries: &StateQueries,
    chain: &mut StateCalls,
    mut set: impl FnMut(&mut W, EntityRef, i32),
) {
    let state = w.grid(entity).state;
    if state == grid_entity_state::MORPHING
        || state == grid_entity_state::WAITING_TO_DEPLOY
        || state == grid_entity_state::FOLLOWING_REMOVED
        || state == grid_entity_state::FOLLOWING_REMOVED_BUILDING
    {
        return;
    }
    if state == grid_entity_state::CASTING {
        chain.push("ability_cast_active".into());
        if !queries.ability_cast_active {
            return;
        }
        if !(config.ability_present && config.ability_holds_state) {
            return;
        }
    }
    chain.push("may_hold_route".into());
    if queries.may_hold_route {
        chain.push("grid_route_flag".into());
        let route_flag = queries.grid_route_flag;
        chain.push("grid_allows_route".into());
        if queries.grid_allows_route_with(route_flag) {
            set(w, entity, grid_entity_state::MOVING);
            return;
        }
    }
    chain.push("has_hit_points".into());
    if queries.has_hit_points {
        set(w, entity, grid_entity_state::STANDING);
        return;
    }
    if config.kamikaze || config.king_tower_middle || config.neutral_object {
        return;
    }
    chain.push("remove".into());
}
