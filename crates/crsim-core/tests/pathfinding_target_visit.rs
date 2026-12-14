//! The targeting visit, first half: the countdowns, the selection and the attack
//! cadence (the rest is in pathfinding_target_visit_reference.rs).

mod pathfinding_target_fixture;

use crsim_core::pathfinding::grid_entities::GridEntities;
use crsim_core::pathfinding::grid_entity_state::{
    ATTACKING, INGAME_PATHFIND, MORPHING, MOVING, SPAWN_PATHFIND,
};
use crsim_core::pathfinding::target::attack_sequence_entry::AttackSequenceEntry;
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_globals::TargetingGlobals;
use pathfinding_target_fixture::no_tables;
use pathfinding_target_fixture::visit::set_up;

#[test]
fn the_leading_countdowns_step() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.knight.load_timer_ms = 700;
    f.knight.retarget_cooldown_ms = 100;

    f.visit();

    assert_eq!(f.knight.load_timer_ms, 650);
    assert_eq!(f.knight.retarget_cooldown_ms, 50);
}

#[test]
fn countdowns_do_not_go_negative() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    // No target, so no attack starts and nothing reloads the countdown behind the step.
    f.q.selection = None;

    f.visit();

    assert_eq!(f.knight.load_timer_ms, 0);
    assert_eq!(f.knight.retarget_cooldown_ms, 0);
}

#[test]
fn the_three_skipped_states() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    for state in [SPAWN_PATHFIND, INGAME_PATHFIND, MORPHING] {
        f.knight.reference = None;
        f.q.grid_mut(f.unit).state = state;

        f.visit();

        assert_eq!(f.knight.reference, None, "state {state}");
        assert_eq!(f.q.selection_calls, 0);
    }
}

#[test]
fn a_unit_without_a_target_reselects() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.q.grid_mut(f.unit).y = 10000;

    f.visit();

    assert_eq!(f.q.selection_calls, 1);
    assert_eq!(f.knight.reference, Some(f.tower));
    assert!(f.outcome.resume_requested);
    assert_eq!(f.q.grid(f.unit).state, MOVING);
}

#[test]
fn the_action_runs_before_the_sequence_steps() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.knight.config = TargetingConfig {
        attack_sequence_mode: 2,
        attack_sequence_length: 2,
        attack_sequence_step_ids: Some(vec![0, 1].into()),
        attack_sequence_entries: Some(vec![
            AttackSequenceEntry::none(),
            AttackSequenceEntry::none(),
        ].into()),
        ..f.knight.config.clone()
    };
    f.knight.reference = Some(f.tower);
    f.q.next_step = 1;

    f.visit();

    assert_eq!(
        f.q.action_saw_step,
        vec![0],
        "the action saw the step the attack started on, the first"
    );
    assert_eq!(f.knight.attack_sequence_index, 1);
}

#[test]
fn the_wind_up_follows_whether_the_hit_landed() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.knight.globals = TargetingGlobals {
        load_first_hit_reset_timer_after_attack: true,
        load_first_hit_keep_loaded_after_discard: true,
        ..TargetingGlobals::standard_1v1()
    };
    f.knight.config = TargetingConfig {
        load_first_hit: true,
        ..f.knight.config.clone()
    };
    f.knight.reference = Some(f.tower);

    // One tick short of the hit speed, so this visit's step lands the hit.
    f.knight.attack_timer_ms = 1150;
    f.q.nothing_lands = true;
    f.visit();

    assert_eq!(f.q.hits.len(), 1);
    assert_eq!(
        f.knight.load_timer_ms, 0,
        "nothing landed, so the wind-up stays spent"
    );

    f.knight.clear_attack();
    f.knight.attack_timer_ms = 1150;
    f.q.nothing_lands = false;
    f.visit();

    assert_eq!(
        f.knight.load_timer_ms, 700,
        "the hit landed, so the wind-up is reloaded"
    );
}

#[test]
fn a_unit_in_range_attacks() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.knight.reference = Some(f.tower);

    f.visit();

    assert_eq!(f.q.grid(f.unit).state, ATTACKING);
    // The whole 700 ms load has run down, so the attack time starts there and takes one step.
    assert_eq!(f.knight.attack_timer_ms, 750);
    assert_eq!(
        f.knight.load_timer_ms, 700,
        "the load countdown is reloaded"
    );
    assert_eq!(f.q.selection_calls, 0);
    assert!(f.q.hits.is_empty());
}

#[test]
fn the_first_hit_lands_at_the_hit_speed() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.knight.reference = Some(f.tower);

    for _ in 0..9 {
        f.visit();
    }
    assert_eq!(f.knight.attack_timer_ms, 1150, "nine visits");
    assert!(
        f.q.hits.is_empty(),
        "no hit before the hit speed is reached"
    );

    f.visit();

    assert_eq!(f.knight.attack_timer_ms, 1200);
    assert_eq!(f.q.hits, vec![[-1, 0, 1]]);
}

#[test]
fn a_partly_recharged_load_is_credited_only_that_part() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.knight.reference = Some(f.tower);
    // The visit's head steps the countdown to 500 before the attack, so 200 of the 700 have
    // recharged when the attack time is loaded.
    f.knight.load_timer_ms = 550;

    f.visit();

    assert_eq!(f.knight.attack_timer_ms, 250);
    for _ in 0..18 {
        f.visit();
    }
    assert!(f.q.hits.is_empty(), "nineteen visits");

    f.visit();

    assert_eq!(f.knight.attack_timer_ms, 1200);
    assert_eq!(f.q.hits.len(), 1);
}
