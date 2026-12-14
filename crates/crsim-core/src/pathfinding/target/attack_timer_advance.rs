//! One attack tick's advance of the attack time: the hold, the step and its halving, the load
//! credit and reload, the round-up, the burst timer and the animation freeze.

use super::attack_sequence_entry::AttackSequenceEntry;
use super::targeting_queries::{TICK_MS, TargetingQueries};
use super::targeting_state::TargetingState;
use crate::pathfinding::math::fixed_math;

/// The config is always `t`'s own, read here as `t.config`.
pub fn advance(t: &mut TargetingState, queries: &impl TargetingQueries) {
    if queries.attack_timers_held() {
        t.attack_timer_ms = 0;
        t.hit_in_progress_without_reference = false;
        t.attack_time_rounded_up = false;
        return;
    }

    let index = t.attack_sequence_index;
    let base = if index != TargetingState::NO_SEQUENCE_STEP {
        // A step past the end of the sequence reads the before-start step.
        let entry = t.config.entry(t.config.step_id(index));
        let multiplier = match entry {
            None => AttackSequenceEntry::DEFAULT_HIT_SPEED_MULTIPLIER,
            Some(entry) => entry.hit_speed_multiplier,
        };
        multiplier / 2
    } else {
        TICK_MS
    };
    let step = queries.scale_time_step(base);
    let hit_speed = t.config.hit_speed;
    if step < 1 {
        t.hit_in_progress_without_reference = false;
        return;
    }

    let mut attack_time = t.attack_timer_ms;
    let round_up = t.charge_strike || t.instant_hit;
    if attack_time == 0 && !round_up && t.attack_start_delay_ms >= 1 {
        // The start delay steps by 50 whatever the step's own length.
        t.attack_timer_ms = 0;
        t.hit_in_progress_without_reference = false;
        t.attack_start_delay_ms = t.attack_start_delay_ms.max(TICK_MS) - TICK_MS;
        return;
    }
    if attack_time == 0 && !round_up {
        let load_time = t.config.load_time;
        let countdown = t.load_timer_ms;
        if load_time <= hit_speed {
            attack_time = load_time - countdown;
            t.attack_timer_ms = attack_time;
            t.load_timer_ms = load_time;
            let into_the_hit =
                attack_time - fixed_math::div_or_zero(attack_time, hit_speed) * hit_speed;
            if into_the_hit >= load_time {
                if t.reference.is_some() {
                    t.hit_in_progress_without_reference = true;
                }
            } else {
                t.hit_in_progress_without_reference = false;
            }
        } else if countdown <= hit_speed {
            if t.reference.is_some() {
                t.hit_in_progress_without_reference = true;
            }
            t.load_timer_ms = 0;
        } else {
            t.attack_timer_ms = 0;
            t.hit_in_progress_without_reference = false;
            return;
        }
    }

    if round_up {
        t.charge_strike = false;
        t.instant_hit = false;
        t.attack_time_rounded_up = true;
        let whole_hits = fixed_math::div_or_zero(attack_time, hit_speed) * hit_speed;
        t.attack_timer_ms = attack_time + hit_speed + (whole_hits - attack_time);
        return;
    }

    let burst = t.burst_progress_ms;
    if burst >= 1 {
        t.burst_progress_ms = burst + step;
    }
    if burst != 0 && t.config.burst_affect_animation {
        t.attack_time_rounded_up = false;
        return;
    }
    t.attack_timer_ms = attack_time + step;
    t.attack_time_rounded_up = false;
}
