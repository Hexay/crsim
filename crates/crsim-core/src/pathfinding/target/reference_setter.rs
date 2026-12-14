//! Stores a new reference on a targeting component: remembers the previous one, resets, rebases
//! or keeps the attack timing, requests the route and remembers where the target stood.

use super::attack_range;
use super::range_test;
use super::reference_validator;
use super::selection_queries::SelectionQueries;
use super::targeting_outcome::TargetingOutcome;
use super::targeting_state::TargetingState;
use crate::pathfinding::grid_entities::EntityRef;

const STATE_DASHING: i32 = 3;

/// Without queries, pass `NoSelectionQueries`: its `on_starting_attack` is a no-op.
pub fn set_reference(
    t: &mut TargetingState,
    reference: Option<EntityRef>,
    force_refresh: bool,
    suppress_wind_up_reload: bool,
    skip_recheck: bool,
    queries: &mut impl SelectionQueries,
    outcome: &mut TargetingOutcome,
) {
    if t.reference == reference && !force_refresh {
        t.store_reference_position(queries);
        return;
    }
    t.previous_reference = t.reference;
    t.reference = reference;
    t.kept_by_pending_damage_check = false;
    t.hit_started = false;

    if let Some(reference) = reference {
        let range = attack_range::attack_range(t, queries);
        let minimum = attack_range::min_range(t);
        let owner = queries.grid(t.owner);
        let in_range =
            range_test::range_test(reference, owner.x, owner.y, range, minimum, false, queries);
        let cfg = &t.config;
        if in_range {
            if cfg.attack_sequence_mode != 0 || cfg.load_after_retarget {
                t.clear_attack();
            } else if t.attack_timer_ms >= 1 && cfg.has_on_starting_attack_action {
                queries.on_starting_attack(t);
            }
        } else {
            let winds_up_before_hitting = cfg.load_first_hit || cfg.load_after_retarget;
            if winds_up_before_hitting && t.attack_timer_ms != 0 {
                let hit_speed = cfg.hit_speed;
                let into_the_hit = if hit_speed == 0 {
                    t.attack_timer_ms
                } else {
                    t.attack_timer_ms - (t.attack_timer_ms / hit_speed) * hit_speed
                };
                t.load_timer_ms = cfg.load_time - into_the_hit;
                t.attack_timer_ms = 0;
                t.hit_in_progress = false;
                t.hit_in_progress_without_reference = false;
            } else if !winds_up_before_hitting {
                t.clear_attack();
            }
        }
        if !skip_recheck {
            // The answer is not used; the re-check exists for what it notifies.
            let _ = queries.validate(t, Some(reference), reference_validator::MODE_RECHECK);
        }
    } else {
        let cfg = &t.config;
        if cfg.load_first_hit || cfg.load_after_retarget {
            if t.globals.load_first_hit_reset_timer_when_zapped && !suppress_wind_up_reload {
                let load_time = cfg.load_time;
                t.clear_attack();
                t.load_timer_ms = load_time;
            }
        } else if cfg.attack_sequence_mode != 0 || cfg.reset_hit_timer_when_no_target {
            t.clear_attack();
        } else if cfg.dash_cooldown > 0 && (cfg.dash_min_range > 0 || cfg.dash_max_range >= 1) {
            let jumping_dash = queries.grid(t.owner).state == STATE_DASHING && cfg.jump_height > 0;
            if !jumping_dash {
                if !(t.dash_windup_ms >= 1 && cfg.jump_height >= 1) {
                    t.dash_windup_ms = 0;
                }
                outcome.resume_requested = true;
            }
        }
    }
    t.special_load_pending = false;
    t.special_load_timer_ms = 0;
    if t.target_lost_timer_ms == 0 && t.movement_component_active {
        outcome.request_route_preparation(queries, t);
    }
    if t.has_reference_listener {
        queries.reference_stored(t, reference);
    }
    t.store_reference_position(queries);
}
