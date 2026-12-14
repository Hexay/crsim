//! The per-tick targeting pass of one entity: the leading countdowns, a dash's hits, the timers,
//! keeping or re-selecting the reference, then the attack decision.
//! split: targeting_visit/keep.rs holds keeping and dropping the reference,
//! targeting_visit/attack_logic.rs whether to attack, targeting_visit/attack.rs the attack itself,
//! targeting_visit/hits.rs the hits sent to the sink.

mod attack;
mod attack_logic;
mod hits;
mod keep;

pub use attack_logic::attack_reset;

use super::reference_setter;
use super::selection_queries::NoSelectionQueries;
use super::target_view::TargetViews;
use super::targeting_outcome::TargetingOutcome;
use super::targeting_queries::{TICK_MS, TargetingQueries};
use super::targeting_state::TargetingState;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::r#move::movement_state::MovementState;

const STATE_SPAWN_PATHFIND: i32 = grid_entity_state::SPAWN_PATHFIND;
const STATE_INGAME_PATHFIND: i32 = grid_entity_state::INGAME_PATHFIND;
const STATE_MORPHING: i32 = grid_entity_state::MORPHING;
const STATE_DASHING: i32 = grid_entity_state::DASHING;
const STATE_JUMPING: i32 = grid_entity_state::JUMPING;
const STATE_ATTACKING: i32 = grid_entity_state::ATTACKING;
const STATE_CASTING: i32 = grid_entity_state::CASTING;

const DASH_KEEP_RANGE_MARGIN: i32 = 1000;

const PROJECTILE_KEEP_EXTENSION: i32 = 500;

/// `e` is the owner (`t.owner`). `cfg`/`globals` are read live from `t`, which nothing in a
/// visit swaps, so they equal their values at entry.
pub fn targeting_visit(
    t: &mut TargetingState,
    e: EntityRef,
    mut movement: Option<&mut MovementState>,
    queries: &mut impl TargetingQueries,
    outcome: &mut TargetingOutcome,
) {
    let step = TICK_MS;

    let skip_selection = t.skip_selection_next_visit;
    t.skip_selection_next_visit = false;
    t.load_timer_ms = t.load_timer_ms.max(step) - step;
    t.retarget_cooldown_ms = t.retarget_cooldown_ms.max(step) - step;

    let state = queries.grid(e).state;
    if state == STATE_SPAWN_PATHFIND || state == STATE_INGAME_PATHFIND || state == STATE_MORPHING {
        return;
    }
    if let Some(reference) = t.reference {
        let q = &*queries;
        let view = q.view(reference);
        t.last_reference_x = view.x(q);
        t.last_reference_y = view.y(q);
        t.last_reference_z = view.z(q);
    }
    if state == STATE_DASHING {
        apply_dash_hits(t, e, movement.as_deref_mut(), queries);
    }

    let mut pushback_blocks = false;
    let mut attack_pushback_runs = false;
    if let Some(m) = movement.as_deref() {
        pushback_blocks = m.pushback_in_flight != 0 || m.block_countdown > 0;
        attack_pushback_runs = m.attack_pushback != 0;
    }
    if t.config.special_charge_time >= 1 {
        t.special_charge_timer_ms += step;
    }
    let attack_block_on_entry = t.attack_block_timer_ms;
    if attack_block_on_entry >= 1 {
        t.attack_block_timer_ms = attack_block_on_entry.max(step) - step;
        if t.attack_block_timer_ms == 0 {
            t.clear_attack();
        }
    }
    if t.resume_delay_ms >= 1 {
        t.resume_delay_elapsed_ms += step;
        if t.resume_delay_elapsed_ms < t.resume_delay_ms {
            return;
        }
        t.resume_delay_elapsed_ms = 0;
        t.resume_delay_ms = 0;
        if t.visit_suspended {
            return;
        }
        t.attack_timer_ms = 1;
        t.attack_resume_flag = true;
    } else if t.visit_suspended {
        return;
    }
    if t.visit_hold_ms >= 1 {
        t.visit_hold_ms = t.visit_hold_ms.max(step) - step;
        return;
    }

    let reference_in_range = keep::check_reference_still_reachable(t, e, queries);
    if t.config.reselects_every_visit && t.retarget_cooldown_ms == 0 {
        clear_reference(t, queries, outcome);
    }
    t.kept_by_pending_damage_check = false;
    let may_attack = keep::decide_whether_to_keep_the_reference(t, queries, reference_in_range);
    if !may_attack {
        keep::reselect(
            t,
            e,
            attack_block_on_entry,
            skip_selection,
            queries,
            outcome,
        );
    }
    keep::keep_dash_windup_consistent(t, e, queries);

    if attack_block_on_entry > 0 {
        tail(t, queries, outcome, false);
        return;
    }
    if state == STATE_DASHING || state == STATE_JUMPING {
        t.dash_windup_ms = 0;
        t.clear_attack();
        tail(t, queries, outcome, false);
        return;
    }
    attack_logic::run_attack_logic(
        t,
        e,
        movement,
        queries,
        outcome,
        pushback_blocks,
        attack_pushback_runs,
    );
}

/// The setter's store of no reference, without selection queries.
pub fn clear_reference(
    t: &mut TargetingState,
    w: &mut impl TargetViews,
    outcome: &mut TargetingOutcome,
) {
    store_no_reference(t, w, outcome, false);
}

/// The store of no reference; `force_refresh` runs the setter's resets even when the unit holds none.
pub fn store_no_reference(
    t: &mut TargetingState,
    w: &mut impl TargetViews,
    outcome: &mut TargetingOutcome,
    force_refresh: bool,
) {
    reference_setter::set_reference(
        t,
        None,
        force_refresh,
        false,
        false,
        &mut NoSelectionQueries(w),
        outcome,
    );
}

fn apply_dash_hits(
    t: &mut TargetingState,
    e: EntityRef,
    mut movement: Option<&mut MovementState>,
    queries: &mut impl TargetingQueries,
) {
    let g = queries.grid_mut(e);
    g.pending_flags |= g.flag_bits.dashing();
    if queries.dash_damage_index(0) < 1 {
        return;
    }
    let (x, y, radius) = {
        let g = queries.grid(e);
        (g.x, g.y, g.collision_radius)
    };
    let found = queries.dash_candidates(x, y, radius);
    for &other in &found {
        let q = &*queries;
        let view = q.view(other);
        let vector_x = view.x(q) - q.grid(e).x;
        let vector_y = view.y(q) - q.grid(e).y;
        let damage_index = q.dash_damage_index(0);
        if q.grid(other).side == q.grid(e).side {
            continue;
        }
        if t.hit_target_ids.contains(&view.id(q)) {
            continue;
        }
        let cfg = &t.config;
        if !cfg.attacks_air && view.air(q) {
            continue;
        }
        if !cfg.attacks_ground && cfg.attacks_air && !view.air(q) {
            continue;
        }
        t.hit_target_ids.push(view.id(q));
        queries.apply_dash_hit(other, damage_index, vector_x, vector_y);
        if queries.view(other).building(queries)
            && let Some(m) = movement.as_deref_mut()
        {
            m.dash_time_ms = 0;
        }
        if t.config.dashing_pushback >= 1 {
            let (from_x, from_y) = (queries.grid(e).x, queries.grid(e).y);
            queries.apply_dash_pushback(other, from_x, from_y, t.config.dashing_pushback);
        }
    }
    queries.release_dash_candidates(found);
}

fn tail(
    t: &mut TargetingState,
    w: &mut impl TargetViews,
    outcome: &mut TargetingOutcome,
    just_attacked: bool,
) {
    if t.burst_delay_timer_ms >= 1 {
        let next = t.burst_delay_timer_ms + TICK_MS;
        t.burst_delay_timer_ms = if next < t.config.burst_delay { next } else { 0 };
    }
    if just_attacked && t.config.drops_reference_after_attack {
        clear_reference(t, w, outcome);
    }
    if t.globals.clear_special_load_on_reference_loss
        && t.reference.is_none()
        && t.movement_component_active
        && t.special_load_pending
    {
        t.special_load_pending = false;
        t.special_load_timer_ms = 0;
    }
}
