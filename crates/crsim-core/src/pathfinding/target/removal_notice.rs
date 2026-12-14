//! What a targeting component does with the news that an entity has left: the reference drop or
//! replacement, the retarget load, the previous reference and the remembered ids.

use super::targeting_state::TargetingState;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};

pub fn entity_removed(
    t: &mut TargetingState,
    removed: EntityRef,
    replacement: Option<EntityRef>,
    w: &impl GridEntities,
) {
    if t.reference.is_some() && t.reference == Some(removed) {
        if let Some(replacement) = replacement {
            t.reference = Some(replacement);
            if t.config.attack_sequence_mode != 0 {
                t.clear_attack();
            }
            t.kept_by_pending_damage_check = false;
            retarget_load(t);
        } else {
            let was_kept = t.kept_by_pending_damage_check;
            t.reference = None;
            t.kept_by_pending_damage_check = false;
            if !was_kept {
                retarget_load(t);
            }
        }
    }
    if t.previous_reference.is_some() && t.previous_reference == Some(removed) {
        t.previous_reference = None;
    }
    // List.remove(Integer.valueOf(id)): the first occurrence only.
    if t.config.remembers_any_targets() {
        let id = w.grid(removed).id;
        if let Some(i) = t.remembered_target_ids.iter().position(|&r| r == id) {
            t.remembered_target_ids.remove(i);
        }
    }
}

fn retarget_load(t: &mut TargetingState) {
    let cfg = &t.config;
    if cfg.load_after_retarget {
        if t.attack_timer_ms >= 1 {
            let load_time = cfg.load_time;
            t.clear_attack();
            t.load_timer_ms = load_time;
        }
        return;
    }
    if cfg.load_first_hit {
        if t.attack_timer_ms >= 1 {
            let credit = cfg.load_time - t.attack_timer_ms;
            t.clear_attack();
            t.load_timer_ms = credit.max(0);
        }
        return;
    }
    if t.attack_timer_ms < 1 || cfg.hit_speed < 2 {
        return;
    }
    if t.globals.attack_finish_time_ms < 1 {
        return;
    }
    if t.visit_suspended || t.burst_progress_ms != 0 || cfg.override_attack_finish_time {
        return;
    }
    t.target_lost_timer_ms = 1;
}
