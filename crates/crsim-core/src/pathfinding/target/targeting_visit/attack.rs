//! The attack: the special load, the dash wind-up and start, the attacking state, the timer's
//! advance, and whether a hit is due.

use super::attack_logic::attack_reset;
use super::{STATE_ATTACKING, STATE_CASTING, hits, tail};
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::target::attack_timer_advance;
use crate::pathfinding::target::range_test;
use crate::pathfinding::target::targeting_outcome::TargetingOutcome;
use crate::pathfinding::target::targeting_queries::{TICK_MS, TargetingQueries};
use crate::pathfinding::target::targeting_state::TargetingState;

#[allow(clippy::too_many_arguments)]
pub(super) fn attack(
    t: &mut TargetingState,
    e: EntityRef,
    mut movement: Option<&mut MovementState>,
    queries: &mut impl TargetingQueries,
    outcome: &mut TargetingOutcome,
    hit_speed: i32,
    burst_delay: i32,
    bursts_before: i32,
    pushback_blocks: bool,
    attack_pushback_runs: bool,
) {
    let reference = t.reference;
    let attack_timer_on_entry = t.attack_timer_ms;
    let within_plain_range =
        reference.is_some_and(|r| range_test::reference_in_range(t, r, 0, queries));
    let owner = queries.grid(e);
    let may_not_attack = (owner.flags & owner.flag_bits.no_attack()) != 0;
    if may_not_attack {
        t.clear_attack();
        t.special_charge_timer_ms = 0;
    }

    let mid_hit = if t.globals.compare_using_hit_started {
        t.hit_in_progress
    } else {
        t.attack_timer_ms % hit_speed > TICK_MS
    };
    let timing_ready = if t.burst_progress_ms <= 0 {
        mid_hit
    } else {
        true
    };

    let owner = queries.grid(e);
    let (owner_x, owner_y) = (owner.x, owner.y);
    if t.config.special_range >= 1
        && !t.special_load_pending
        && (owner.flags & owner.flag_bits.no_special_attack()) == 0
        && let Some(r) = reference
        && range_test::range_test(
            r,
            owner_x,
            owner_y,
            t.config.special_range,
            t.config.special_min_range,
            false,
            queries,
        )
        && !t.hit_target_ids.contains(&queries.view(r).id(queries))
        && !(queries.view(r).building(queries) && t.config.special_ignore_buildings)
    {
        t.special_load_timer_ms = t.config.special_load_time;
        t.special_load_pending = true;
        queries.turn_toward(Some(r));
    }
    let special_ready = t.special_load_pending && t.special_load_timer_ms < 1;
    if t.special_load_pending
        && let Some(r) = reference
        && t.special_load_timer_ms >= 1
    {
        t.special_load_timer_ms = (t.special_load_timer_ms - queries.time_step_ms()).max(0);
        queries.turn_toward(Some(r));
        tail(t, queries, outcome, false);
        return;
    }
    if let Some(r) = reference
        && (!t.special_load_pending || t.special_load_timer_ms < 1)
    {
        let in_dash_range = queries.dash_range_reached(t, r);
        if !may_not_attack && in_dash_range && !timing_ready {
            if t.dash_windup_ms <= 0 {
                t.dash_windup_ms = t.config.dash_cooldown;
            }
            t.dash_windup_ms = (t.dash_windup_ms - queries.time_step_ms()).max(0);
            queries.turn_toward(Some(r));
            if t.dash_windup_ms > 0 {
                tail(t, queries, outcome, false);
                return;
            }
            t.dash_windup_ms = if t.config.dash_landing_time > 0 {
                0
            } else {
                t.config.dash_cooldown
            };
            let q = &*queries;
            let mut aim_x = q.view(r).x(q);
            let mut aim_y = q.view(r).y(q);
            if t.config.dash_stops_at_contact && t.config.dash_distance == 0 {
                // Aimed at the reference's edge: pulled back toward the unit by both radii.
                let owner = q.grid(e);
                let mut back = [owner.x - aim_x, owner.y - aim_y];
                fixed_math::normalize(&mut back, q.view(r).radius(q) + owner.collision_radius);
                aim_x += back[0];
                aim_y += back[1];
            }
            let radius = q.view(r).radius(q);
            queries.start_dash(t, movement.as_deref_mut(), r, aim_x, aim_y, radius);
            tail(t, queries, outcome, false);
            return;
        }
    }

    let mut proceed = if may_not_attack {
        timing_ready && !pushback_blocks
    } else {
        !pushback_blocks && (within_plain_range || special_ready || timing_ready)
    };
    if proceed && queries.grid(e).state == STATE_CASTING && !queries.ability_in_progress() {
        proceed = false;
    }
    if !proceed {
        let ready = if t.config.load_first_hit {
            pushback_blocks && timing_ready
        } else {
            pushback_blocks && timing_ready && t.config.load_after_retarget
        };
        if !ready || attack_pushback_runs {
            attack_reset(t, outcome);
        } else {
            outcome.resume_requested = true;
        }
        tail(t, queries, outcome, false);
        return;
    }

    let special_hit = special_ready;
    if t.config.dash_cooldown > 0 {
        t.dash_windup_ms = 0;
    }
    // From another state with the timer at 0 the entry's start delay is armed (see AttackTimerAdvance).
    if queries.grid(e).state != STATE_ATTACKING && t.attack_timer_ms == 0 {
        t.attack_start_delay_ms = t.config.attack_start_delay_at(t.attack_sequence_index);
    }
    queries.set_state(t, movement, e, STATE_ATTACKING);
    // The turn reads the reference the setter left.
    if let Some(r) = t.reference {
        queries.turn_toward(Some(r));
    }
    let hits_before = attack_timer_on_entry / hit_speed;
    attack_timer_advance::advance(t, queries);
    t.hit_in_progress = t.attack_timer_ms % hit_speed > TICK_MS;
    // The action runs before the sequence steps on, so it sees the step the attack started with.
    if attack_timer_on_entry == 0 || t.attack_timer_ms / hit_speed > hits_before {
        queries.on_starting_attack(t);
    }
    if (t.config.attack_sequence_mode & !1) == 2 {
        t.attack_sequence_index = queries.next_attack_sequence_step(t.attack_timer_ms);
    }
    let hit_pending = t.attack_timer_ms / hit_speed > hits_before;
    let mut hit_ready = false;
    #[allow(clippy::if_same_then_else)]
    if hit_pending {
        if reference.is_some() {
            hit_ready = t.special_load_timer_ms == 0;
        } else if t.hit_in_progress_without_reference && !queries.stops_without_target(t) {
            hit_ready = t.special_load_timer_ms == 0;
        }
    }
    let bursts_now = if burst_delay >= 1 {
        t.burst_progress_ms / burst_delay
    } else {
        0
    };
    if bursts_now > bursts_before {
        if bursts_now == t.config.burst - 1 {
            t.burst_progress_ms = 0;
            t.burst_delay_timer_ms = TICK_MS;
        }
        hit_ready = true;
    }
    let dash_time = t.config.attack_dash_time;
    if (dash_time + t.attack_timer_ms) / hit_speed > (dash_time + attack_timer_on_entry) / hit_speed
    {
        if let Some(r) = t.reference {
            queries.turn_toward(Some(r));
        } else if t.hit_in_progress_without_reference && !queries.stops_without_target(t) {
            queries.turn_toward(None);
        }
    }
    if !(special_hit || hit_ready) {
        tail(t, queries, outcome, false);
        return;
    }

    let keeps_attacking = if burst_delay >= 1 && (t.burst_progress_ms | bursts_now) == 0 {
        t.burst_origin_x = t.last_reference_x;
        t.burst_origin_y = t.last_reference_y;
        t.burst_progress_ms = TICK_MS;
        if t.config.burst_keep_target {
            t.reference = None;
        }
        false
    } else {
        t.hit_in_progress = false;
        t.hit_in_progress_without_reference = false;
        true
    };
    if special_hit {
        let list_it = t.config.special_attacks_to_ignore_list || t.config.special_range <= 0;
        if list_it {
            let id = match t.reference {
                Some(r) => queries.view(r).id(queries),
                None => queries.null_target_id(),
            };
            t.hit_target_ids.push(id);
        }
    }

    hits::apply_hits(t, queries, burst_delay, bursts_now);
    if t.config.attack_sequence_mode == 1 && t.config.attack_sequence_length != 0 {
        t.attack_sequence_index = (t.attack_sequence_index + 1) % t.config.attack_sequence_length;
    }
    tail(t, queries, outcome, keeps_attacking);
}
