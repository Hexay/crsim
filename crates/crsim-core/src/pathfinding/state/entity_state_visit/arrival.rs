//! The visit's helpers: pathfind arrival, the immunity accumulator, the ability follow-up step and
//! the first-write position seeding.

use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::state::resume_helper::StateCalls;
use crate::pathfinding::state::state_queries::StateQueries;
use crate::pathfinding::state::state_setter::StateSetter;
use crate::pathfinding::state::state_timers::StateTimers;
use crate::pathfinding::state::state_visit_config::StateVisitConfig;
use crate::pathfinding::state::state_visit_globals::StateVisitGlobals;

const TICK_MS: i32 = 50;

/// The x value that marks an entity's position as never having been written.
const UNSET_POSITION: i32 = i32::MAX;

/// Returns true while the unit holds the follow-up state.
pub(super) fn follow_up_step<W: GridEntities + ?Sized>(
    w: &mut W,
    entity: EntityRef,
    timers: &mut StateTimers,
    movement: Option<&mut MovementState>,
    config: &StateVisitConfig,
    setter: &mut impl StateSetter<W>,
) -> bool {
    timers.ability_countdown -= 1;
    if timers.ability_countdown > 0 {
        if config.ability_present {
            w.grid_mut(entity).pending_flags |= config.ability_state_flags;
        }
        return true;
    }
    setter.set_state_held(w, entity, grid_entity_state::STANDING, timers, movement);
    false
}

/// Returns the state word the rest of the visit should use.
#[allow(clippy::too_many_arguments)]
pub fn arrival<W: GridEntities + ?Sized>(
    w: &mut W,
    entity: EntityRef,
    component: &mut MovementState,
    timers: &mut StateTimers,
    config: &StateVisitConfig,
    queries: &StateQueries,
    chain: &mut StateCalls,
    setter: &mut impl StateSetter<W>,
) -> i32 {
    let explicit_x = component.explicit_x;
    let explicit_y = component.explicit_y;
    if explicit_x >= 0 && explicit_y >= 0 {
        let e = w.grid_mut(entity);
        set_position(e, explicit_x, explicit_y);
        e.z = config.flying_height;
    }
    let state = w.grid(entity).state;
    if state == grid_entity_state::INGAME_PATHFIND {
        component.explicit_x = -1;
        component.explicit_y = -1;
        chain.push("pathfind_arrival".into());
        if config.ingame_pathfind_ends_in_deploy {
            setter.set_state_held(w, entity, grid_entity_state::DEPLOYING, timers, Some(component));
            chain.push("pathfind_arrival_deploy".into());
        } else {
            setter.set_state_held(w, entity, grid_entity_state::MOVING, timers, Some(component));
        }
        if let Some(action) = &config.on_ingame_pathfind_stop_action {
            chain.push(action.clone().into());
        }
        return w.grid(entity).state;
    }
    if state == grid_entity_state::SPAWN_PATHFIND {
        component.explicit_x = -1;
        component.explicit_y = -1;
        if config.deploy_time_ms != 0 {
            setter.set_state_held(w, entity, grid_entity_state::DEPLOYING, timers, Some(component));
            let e = w.grid_mut(entity);
            e.dir_x = 0;
            e.dir_y = if queries.team == 0 { 256 } else { -256 };
        } else {
            setter.set_state_held(w, entity, grid_entity_state::MOVING, timers, Some(component));
        }
        chain.push("spawn_arrival".into());
        if config.spawn_pathfind_morph {
            chain.push("spawn_pathfind_morph".into());
        }
        return w.grid(entity).state;
    }
    state
}

/// Clears the immunity once it has lasted longer than the attack-finish time: the sixth visit.
pub fn accumulate(timers: &mut StateTimers, globals: &StateVisitGlobals) {
    timers.spawn_immune_elapsed_ms += TICK_MS;
    if timers.spawn_immune_elapsed_ms > globals.attack_finish_time_ms {
        timers.spawn_immune = false;
    }
}

pub(super) fn set_position(entity: &mut GridEntity, x: i32, y: i32) {
    if entity.x == UNSET_POSITION {
        entity.prev_x = x;
        entity.prev_y = y;
    }
    entity.x = x;
    entity.y = y;
}
