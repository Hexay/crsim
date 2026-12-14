//! Keeping or dropping the reference: the keep range, the validator's answers, the re-selection and
//! the checks that drop a reference just taken, and the dash wind-up's consistency.

use super::{
    DASH_KEEP_RANGE_MARGIN, PROJECTILE_KEEP_EXTENSION, STATE_INGAME_PATHFIND, clear_reference,
};
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::target::range_test;
use crate::pathfinding::target::reference_validator;
use crate::pathfinding::target::targeting_outcome::TargetingOutcome;
use crate::pathfinding::target::targeting_queries::{TICK_MS, TargetingQueries};
use crate::pathfinding::target::targeting_state::TargetingState;

pub(super) fn check_reference_still_reachable(
    t: &TargetingState,
    e: EntityRef,
    w: &impl GridEntities,
) -> bool {
    let Some(reference) = t.reference else {
        return false;
    };
    let cfg = &t.config;
    let globals = &t.globals;
    let owner = w.grid(e);
    let no_extension = cfg.is_building
        || (owner.flags & owner.flag_bits.ignore_range_extension_to_keep_target()) != 0;
    let extension = if no_extension {
        0
    } else {
        globals.range_extension_to_keep_target
    };
    let mut in_range = range_test::reference_in_range(t, reference, extension, w);
    if !in_range
        && globals.preserve_target_if_hit_started
        && cfg.has_projectile
        && range_test::reference_in_range(t, reference, PROJECTILE_KEEP_EXTENSION, w)
        && cfg.hit_speed != 0
    {
        in_range = t.attack_timer_ms % cfg.hit_speed > TICK_MS;
    }
    in_range
}

pub(super) fn decide_whether_to_keep_the_reference(
    t: &mut TargetingState,
    queries: &impl TargetingQueries,
    reference_in_range: bool,
) -> bool {
    if t.reference.is_none() {
        return reference_in_range;
    }
    if !reference_in_range {
        return false;
    }
    if queries.validate_reference(t, reference_validator::MODE_TAKE) {
        return true;
    }
    if t.hit_started
        && t.config.keep_target_with_pending_damage
        && t.globals.current_target_ignores_pending_damage
    {
        let kept = queries.validate_reference(t, reference_validator::MODE_RECHECK);
        t.kept_by_pending_damage_check = kept;
        return kept;
    }
    false
}

pub(super) fn reselect(
    t: &mut TargetingState,
    e: EntityRef,
    attack_block_on_entry: i32,
    skip_selection: bool,
    queries: &mut impl TargetingQueries,
    outcome: &mut TargetingOutcome,
) {
    if t.config.attack_sequence_mode != 0
        && let Some(reference) = t.reference
        && queries.validate_reference(t, reference_validator::MODE_TAKE)
        && !range_test::reference_in_range(t, reference, 0, queries)
        && t.attack_timer_ms >= 1
    {
        clear_reference(t, queries, outcome);
        t.target_lost_timer_ms = 1;
    }
    if t.retarget_cooldown_ms == 0 {
        let idle =
            !(attack_block_on_entry > 0 || t.target_lost_timer_ms != 0 || t.burst_progress_ms >= 1);
        if idle {
            if !skip_selection {
                t.reference = queries.run_selection(t, outcome);
            }
        } else if !skip_selection && t.config.reselects_every_visit {
            t.reference = queries.run_selection(t, outcome);
        }
    }
    let Some(reference) = t.reference else {
        return;
    };
    if queries.grid(reference).state == STATE_INGAME_PATHFIND {
        clear_reference(t, queries, outcome);
    }
    let Some(reference) = t.reference else {
        return;
    };
    let (x, y) = (queries.grid(e).x, queries.grid(e).y);
    if t.dash_windup_ms >= 1
        && !range_test::range_test(
            reference,
            x,
            y,
            t.config.dash_max_range + DASH_KEEP_RANGE_MARGIN,
            0,
            false,
            queries,
        )
    {
        clear_reference(t, queries, outcome);
    }
    if let Some(reference) = t.reference {
        let target = queries.grid(reference);
        if (target.flags & target.flag_bits.untargetable()) != 0 {
            clear_reference(t, queries, outcome);
        }
    }
}

pub(super) fn keep_dash_windup_consistent(
    t: &mut TargetingState,
    e: EntityRef,
    queries: &impl TargetingQueries,
) {
    if t.config.dash_cooldown <= 0 {
        return;
    }
    let owner = queries.grid(e);
    if t.dash_windup_ms >= 1 && (owner.flags & owner.flag_bits.no_dash()) != 0 {
        t.dash_windup_ms = 0;
    }
    let keep = t
        .reference
        .is_some_and(|reference| queries.dash_range_reached(t, reference));
    if keep {
        return;
    }
    if queries.has_buff_component() {
        if queries.time_step_ms() != 0 {
            t.dash_windup_ms = 0;
        }
    } else {
        t.dash_windup_ms = 0;
    }
}
