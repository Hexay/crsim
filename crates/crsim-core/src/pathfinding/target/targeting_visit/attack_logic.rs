//! Whether the unit attacks this tick: the idle attack without a reference, the target-lost
//! countdown and the attack reset, before the attack itself (attack.rs).

use super::attack::attack;
use super::tail;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::target::targeting_outcome::TargetingOutcome;
use crate::pathfinding::target::targeting_queries::{TICK_MS, TargetingQueries};
use crate::pathfinding::target::targeting_state::TargetingState;

pub(super) fn run_attack_logic(
    t: &mut TargetingState,
    e: EntityRef,
    movement: Option<&mut MovementState>,
    queries: &mut impl TargetingQueries,
    outcome: &mut TargetingOutcome,
    pushback_blocks: bool,
    attack_pushback_runs: bool,
) {
    let hit_speed = t.config.hit_speed;
    if t.reference.is_none() {
        let idle_attack = t.hit_in_progress_without_reference
            || t.attack_block_timer_ms < 0
            || t.burst_progress_ms >= 1;
        if idle_attack && !queries.stops_without_target(t) {
            if hit_speed == 0 {
                return;
            }
            let burst_delay = t.config.burst_delay;
            let bursts_before = if burst_delay != 0 {
                t.burst_progress_ms / burst_delay
            } else {
                0
            };
            attack(
                t,
                e,
                movement,
                queries,
                outcome,
                hit_speed,
                burst_delay,
                bursts_before,
                pushback_blocks,
                attack_pushback_runs,
            );
            return;
        }
        if t.target_lost_timer_ms >= 1 {
            t.target_lost_timer_ms += TICK_MS;
            let limit = if t.config.override_attack_finish_time {
                t.config.attack_finish_time
            } else {
                t.globals.attack_finish_time_ms
            };
            if t.target_lost_timer_ms < limit {
                tail(t, queries, outcome, false);
                return;
            }
            t.clear_attack();
            tail(t, queries, outcome, false);
            return;
        }
        if !t.config.is_building || queries.building_keeps_attacking() {
            attack_reset(t, outcome);
        }
        tail(t, queries, outcome, false);
        return;
    }
    if hit_speed == 0 {
        return;
    }
    let burst_delay = t.config.burst_delay;
    let bursts_before = if burst_delay != 0 {
        t.burst_progress_ms / burst_delay
    } else {
        0
    };
    attack(
        t,
        e,
        movement,
        queries,
        outcome,
        hit_speed,
        burst_delay,
        bursts_before,
        pushback_blocks,
        attack_pushback_runs,
    );
}

pub fn attack_reset(t: &mut TargetingState, outcome: &mut TargetingOutcome) {
    if t.burst_delay_timer_ms != 0 {
        return;
    }
    t.clear_attack();
    outcome.resume_requested = true;
}
