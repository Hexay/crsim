//! The per-entity visit that runs once a tick after every component pass; its numbered blocks run
//! in a fixed order with early returns. split: entity_state_visit/arrival.rs holds arrival,
//! accumulate, the follow-up step and set_position.

mod arrival;

pub use arrival::{accumulate, arrival};
use arrival::{follow_up_step, set_position};

use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::state::followed_object::FollowedObjects;
use crate::pathfinding::state::resume_helper::{self, StateCalls};
use crate::pathfinding::state::state_queries::{StateHooks, StateQueries};
use crate::pathfinding::state::state_setter::StateSetter;
use crate::pathfinding::state::state_timers::StateTimers;
use crate::pathfinding::state::state_visit_config::StateVisitConfig;
use crate::pathfinding::state::state_visit_globals::StateVisitGlobals;

const TICK_MS: i32 = 50;

/// `movement` is None when the entity has no movement component. Every state change
/// goes through `set_state_held`, handing the setter the timers and movement the visit holds.
#[allow(clippy::too_many_arguments)]
pub fn state_visit<W: FollowedObjects + ?Sized>(
    w: &mut W,
    entity: EntityRef,
    timers: &mut StateTimers,
    mut movement: Option<&mut MovementState>,
    config: &StateVisitConfig,
    globals: &StateVisitGlobals,
    queries: &StateQueries,
    hooks: &mut impl StateHooks<W>,
    chain: &mut StateCalls,
    setter: &mut impl StateSetter<W>,
) {
    timers.dash_immunity_at_visit_ms = timers.dash_immunity_remaining_ms;
    // 1. A unit that ran out of route while pathfinding has arrived.
    let mut word = w.grid(entity).state;
    if (w.grid(entity).state & !1) == grid_entity_state::SPAWN_PATHFIND {
        let component = if w.grid(entity).movement_active {
            movement.as_deref_mut()
        } else {
            None
        };
        let e = w.grid_mut(entity);
        e.pending_flags |= e.flag_bits.disable_physical();
        let blocked = e.flag_bits.no_move_allow_attract() | e.flag_bits.no_move();
        let captured = e.flag_bits.captured();
        let flags = e.flags;
        match component {
            Some(component)
                if component.route.is_empty()
                    && (flags & blocked) == 0
                    && (flags & captured) == 0 =>
            {
                word = arrival(w, entity, component, timers, config, queries, chain, setter);
            }
            _ => {
                word = w.grid(entity).state;
            }
        }
    }

    // 2. Elapsed time; the immunity advances in every state.
    if grid_entity_state::in_mask(word, grid_entity_state::DELAY_SKIP_MASK) {
        if timers.spawn_immune {
            accumulate(timers, globals);
        }
    } else {
        w.grid_mut(entity).delay += TICK_MS;
        if timers.spawn_immune {
            accumulate(timers, globals);
        }
    }

    // 3. A staggered unit counts down and nothing else happens this visit.
    if w.grid(entity).state == grid_entity_state::WAITING_TO_DEPLOY {
        let e = w.grid_mut(entity);
        e.delay = e.delay.max(TICK_MS) - TICK_MS;
        if e.delay == 0 {
            setter.set_state_held(w, entity, grid_entity_state::DEPLOYING, timers, movement.as_deref_mut());
        }
        return;
    }

    // 4. A landed dash: the landing end runs before the moving state is asked for.
    if w.grid(entity).block_countdown_ms >= 1 {
        let e = w.grid_mut(entity);
        e.block_countdown_ms += TICK_MS;
        if e.block_countdown_ms >= config.dash_landing_time_ms {
            e.block_countdown_ms = 0;
            chain.push("dash_landed".into());
            hooks.landing_end(w, entity, timers, movement.as_deref_mut());
            setter.set_state_held(w, entity, grid_entity_state::MOVING, timers, movement.as_deref_mut());
        }
    }

    // 5. The caller's not-attacking section, then a Kamikaze row's drain.
    hooks.not_attacking(w, entity, timers, movement.as_deref_mut());
    hooks.kamikaze_drain(w, entity, timers, movement.as_deref_mut());

    // 6. Pending damage, and removal of a unit that has no hit points left.
    let e = w.grid_mut(entity);
    e.pending_damage_duration_ms = e.pending_damage_duration_ms.max(TICK_MS) - TICK_MS;
    chain.push("has_hit_points".into());
    if !queries.has_hit_points
        && !config.king_tower_middle
        && w.grid(entity).deploy_countdown == 0
        && !config.neutral_object
    {
        if config.kamikaze {
            chain.push("remove".into());
        }
        timers.removal_requested = true;
    }

    // 7. Dash immunity is topped up while the unit is protected and counted down otherwise.
    // The branch chain is kept as written, duplicate arms included.
    #[allow(clippy::if_same_then_else)]
    let top_up = if queries.protected_from_damage && queries.protection_applies {
        true
    } else if timers.attached {
        true
    } else if w.grid(entity).state == grid_entity_state::DASHING
        && config.dash_immune_to_damage_time_ms > 0
    {
        true
    } else {
        timers.stops_at_goal_row
    };
    if top_up {
        timers.dash_immunity_remaining_ms = config.dash_immune_to_damage_time_ms;
    } else {
        timers.dash_immunity_remaining_ms -= TICK_MS;
    }

    // 8. A requested ability starts, or its cooldown is held.
    if timers.ability_ready {
        chain.push("ability_trigger_ready".into());
        if hooks.ability_trigger_ready(w, entity, timers, movement.as_deref_mut()) {
            timers.ability_ready = false;
            setter.set_state_held(w, entity, grid_entity_state::CASTING, timers, movement.as_deref_mut());
        } else {
            let e = w.grid_mut(entity);
            e.pending_flags |= e.flag_bits.ability_cooldown_paused();
        }
    }

    // 9. The casting and follow-up countdowns.
    if w.grid(entity).state == grid_entity_state::CASTING {
        let e = w.grid_mut(entity);
        e.pending_flags |= e.flag_bits.casting_ability();
        chain.push("ability_cast_active".into());
        if queries.ability_cast_active && config.ability_present && config.ability_holds_state {
            resume_helper::resume_with(w, entity, config, queries, chain, |w, e, s| {
                setter.set_state_held(w, e, s, timers, movement.as_deref_mut())
            });
        } else {
            hooks.cast_orientation(w, entity, timers, movement.as_deref_mut());
            timers.ability_warning_countdown -= 1;
            timers.ability_countdown -= 1;
            if timers.ability_warning_countdown == 0 {
                chain.push("ability_warning".into());
                hooks.ability_effect(w, entity, timers, movement.as_deref_mut());
            }
            if timers.ability_countdown <= 0 && w.grid(entity).state == grid_entity_state::CASTING {
                setter.set_state_held(w, entity, grid_entity_state::STANDING, timers, movement.as_deref_mut());
            }
        }
    }
    let mut holding_follow_up = false;
    if w.grid(entity).state == grid_entity_state::ABILITY_FOLLOW_UP {
        holding_follow_up = follow_up_step(w, entity, timers, movement.as_deref_mut(), config, setter);
        if holding_follow_up {
            word = grid_entity_state::ABILITY_FOLLOW_UP;
        }
    }

    // 10. A unit removed from play follows whatever it was attached to.
    if !holding_follow_up {
        if w.grid(entity).state == grid_entity_state::FOLLOWING_REMOVED_BUILDING
            && timers.follow_target.is_none()
        {
            setter.set_state_held(w, entity, grid_entity_state::STANDING, timers, movement.as_deref_mut());
        }
        if w.grid(entity).state == grid_entity_state::FOLLOWING_REMOVED {
            if let Some(target) = timers.follow_target {
                let copy_x = w.grid(entity).prev_x;
                let copy_y = w.grid(entity).prev_y;
                let (fx, fy) = (w.followed_x(target), w.followed_y(target));
                let e = w.grid_mut(entity);
                set_position(e, fx, fy);
                if e.x != copy_x || e.y != copy_y {
                    e.dir_x = e.x - copy_x;
                    e.dir_y = e.y - copy_y;
                }
            } else {
                setter.set_state_held(w, entity, grid_entity_state::STANDING, timers, movement.as_deref_mut());
            }
            chain.push("visit_tail".into());
            return;
        }
        word = w.grid(entity).state;
    }

    // 11. The deployment countdown, and the resume that ends it.
    if word == grid_entity_state::CLONE_SETUP || w.grid(entity).deploy_countdown >= 1 {
        let remaining = if config.deploy_time_affected_by_character_speed {
            chain.push("scaled_deploy_step".into());
            w.grid(entity).deploy_countdown - queries.scaled_deploy_step_ms
        } else {
            w.grid(entity).deploy_countdown - TICK_MS
        };
        w.grid_mut(entity).deploy_countdown = remaining.max(0);
        if remaining > 0 {
            return;
        }
        if w.grid(entity).state == grid_entity_state::CLONE_SETUP {
            return;
        }
        resume_helper::resume_with(w, entity, config, queries, chain, |w, e, s| {
            setter.set_state_held(w, e, s, timers, movement.as_deref_mut())
        });
        // The hide handler below reads the state this deploy-end visit leaves.
        if config.hide_before_first_hit || config.hides_when_not_attacking {
            chain.push("deploy_end_visit".into());
            hooks.deploy_end_visit(w, entity, timers, movement.as_deref_mut());
        }
    }

    // 12. A unit that has walked to its own goal row stops there.
    if w.grid(entity).state == grid_entity_state::MOVING && timers.stops_at_goal_row {
        chain.push("goal_row".into());
        if queries.goal_row == fixed_math::div_or_zero(w.grid(entity).y, 500) {
            setter.set_state_held(w, entity, grid_entity_state::STANDING, timers, movement.as_deref_mut());
        }
    }

    chain.push("elixir".into());

    if config.hides_when_not_attacking || config.hide_before_first_hit {
        chain.push("hide".into());
        hooks.hide(w, entity, timers, movement.as_deref_mut());
    }

    chain.push("spawner".into());

    // 13. A morph counts down and the unit stands when it ends.
    if w.grid(entity).state == grid_entity_state::MORPHING {
        timers.morph_countdown_ms = timers.morph_countdown_ms.max(TICK_MS) - TICK_MS;
        if timers.morph_countdown_ms == 0 {
            setter.set_state_held(w, entity, grid_entity_state::STANDING, timers, movement);
        }
    }
    chain.push("visit_tail".into());
}
