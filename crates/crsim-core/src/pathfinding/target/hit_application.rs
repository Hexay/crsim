//! One hit of an attack: what it writes back into the attacker's component, whether it lands (the
//! long-distance cancel) and the damage, launch or entry action it carries. Answers true when
//! nothing landed, which is what the visit's sink answers.

use super::attack_range;
use super::direct_hit;
use super::hit_queries::{self, HitQueries};
use super::range_test;
use super::targeting_state::TargetingState;
use crate::pathfinding::grid_entities::EntityRef;

/// `apply(t, target, queries)`: a single-target attack's hit.
pub fn apply(
    t: &mut TargetingState,
    target: Option<EntityRef>,
    queries: &mut impl HitQueries,
) -> bool {
    apply_sequenced(t, target, -1, queries)
}

/// `apply(t, target, sequenceIndex, queries)`: the last hit of its attack.
pub fn apply_sequenced(
    t: &mut TargetingState,
    target: Option<EntityRef>,
    sequence_index: i32,
    queries: &mut impl HitQueries,
) -> bool {
    apply_with_last(t, target, sequence_index, true, queries)
}

/// `apply(t, target, sequenceIndex, last, queries)`.
pub fn apply_with_last(
    t: &mut TargetingState,
    target: Option<EntityRef>,
    sequence_index: i32,
    last: bool,
    queries: &mut impl HitQueries,
) -> bool {
    t.hit_started = true;
    if queries.attack_forbidden() {
        return true;
    }
    let missed = cancelled_for_distance(t, target, queries);
    if !missed {
        queries.hit_allowed();
    }
    if !(t.config.load_first_hit && t.globals.load_first_hit_keep_loaded_after_discard && missed) {
        t.load_timer_ms = t.config.load_time;
    }
    let special = special_due(t);
    if special {
        t.special_charge_timer_ms = 0;
    } else if t.config.special_charge_time <= 0 {
        t.special_charge_timer_ms += 1;
    }
    let mut damage = if special {
        queries.special_damage()
    } else {
        queries.damage()
    };
    if !missed {
        queries.attack_counted();
    }
    if t.config.stop_time_after_attack >= 1 {
        t.attack_block_timer_ms = t.config.stop_time_after_attack;
    }
    let fires = if queries.entry_decides_projectile() {
        queries.entry_fires()
    } else {
        t.config.has_projectile || (special && t.config.has_special_projectile)
    };
    let entry_action = queries.entry_action();
    let mut special_attack = special;
    if queries.projectile_overridden() && (!fires || entry_action) {
        std::panic::panic_any(crsim_tables::Refusal::new(
            "a buff's projectile in place of a direct hit or an attack sequence entry's action is \
             not modelled",
        ));
    }
    if entry_action {
        queries.run_entry_action(target);
        if !missed {
            queries.buff_on_damage(target);
        }
    } else if !fires {
        let (dealt, charged_hit) = charged(t, damage, queries);
        damage = dealt;
        special_attack |= charged_hit;
        direct_hit::resolve(t, target, damage, missed, queries);
        if !missed {
            queries.buff_on_damage(target);
        }
    } else if !missed {
        queries.launch_projectiles(t, target, sequence_index, special);
    }
    let special_load = t.special_load_pending;
    t.special_load_pending = false;
    if !missed {
        queries.run_attack_action(target);
        queries.run_additional_attack_action(target, special_attack);
        queries.run_attack_self_action();
    }
    if !missed && !entry_action && !special_load && last && queries.hit_listeners() {
        queries.attack_ended();
    }
    if !missed || !queries.skips_end_of_discarded_hit() {
        queries.hit_ended();
    }
    missed
}

/// The hit's damage and whether it was a charged hit.
fn charged(t: &TargetingState, damage: i32, queries: &mut impl HitQueries) -> (i32, bool) {
    let progress = queries.charge_progress();
    if progress == hit_queries::NO_CHARGE {
        return (damage, false);
    }
    let charged_hit = progress >= hit_queries::CHARGE_COMPLETE;
    let dealt = if charged_hit { queries.charged_damage() } else { damage };
    if !t.config.keep_charging_after_attack {
        queries.reset_charge();
    }
    (dealt, charged_hit)
}

fn cancelled_for_distance(
    t: &TargetingState,
    target: Option<EntityRef>,
    queries: &impl HitQueries,
) -> bool {
    let cfg = &t.config;
    let globals = &t.globals;
    let Some(target) = target else {
        return false;
    };
    if !globals.cancel_hit_from_long_distance
        || cfg.is_building
        || (cfg.dash_cooldown > 0 && cfg.dash_immune_to_damage_time > 0)
    {
        return false;
    }
    let range =
        attack_range::attack_range(t, queries) + globals.cancel_hit_from_long_distance_range;
    let owner = queries.grid(t.owner);
    !range_test::range_test(target, owner.x, owner.y, range, 0, false, queries)
}

fn special_due(t: &TargetingState) -> bool {
    if t.special_load_pending {
        return true;
    }
    if t.config.special_charge_time < 1 {
        return false;
    }
    t.special_charge_timer_ms >= t.config.special_charge_time
}
