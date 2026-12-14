//! The targeting visit, second half: the lock through the setter, losing and
//! dropping the reference, the attack's blockers, the skips and the keep extension.

mod pathfinding_target_fixture;

use crsim_core::pathfinding::grid_entities::GridEntities;
use crsim_core::pathfinding::grid_entity_state::{ATTACKING, MOVING};
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_visit::clear_reference;
use pathfinding_target_fixture::{bits, no_tables};
use pathfinding_target_fixture::visit::set_up;

#[test]
fn the_lock_goes_through_the_state_setter() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.q.requested = Some(Vec::new());
    f.knight.reference = Some(f.tower);

    f.visit();

    assert_eq!(f.q.requested, Some(vec![ATTACKING]));
    assert_eq!(f.q.grid(f.unit).state, MOVING);
    assert_eq!(f.knight.attack_timer_ms, 750);
}

#[test]
fn a_dead_target_is_given_up() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.knight.reference = Some(f.tower);
    f.visit();
    assert_eq!(f.q.grid(f.unit).state, ATTACKING);
    assert!(
        f.knight.hit_in_progress_without_reference,
        "a fully loaded first swing counts as started"
    );

    f.q.grid_mut(f.tower).alive = false;
    f.q.selection = None;

    f.visit();

    // The reference is gone, but the swing that had started is carried through without one.
    assert_eq!(f.knight.reference, None);
    assert!(!f.outcome.resume_requested);
    assert_eq!(f.q.grid(f.unit).state, ATTACKING);
    assert_eq!(f.knight.attack_timer_ms, 800);

    for _ in 0..8 {
        f.visit();
    }
    assert_eq!(f.q.hits.len(), 1, "the swing lands, on nothing");
    assert!(!f.knight.hit_in_progress_without_reference);

    f.visit();

    assert!(
        f.outcome.resume_requested,
        "with the swing over, the unit resumes"
    );
    assert_eq!(f.knight.attack_timer_ms, 0);
}

#[test]
fn clearing_the_reference_asks_for_a_route() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.knight.reference = Some(f.tower);
    f.knight.attack_timer_ms = 600;

    clear_reference(&mut f.knight, &mut f.q, &mut f.outcome);

    assert_eq!(f.knight.reference, None);
    assert_eq!(f.knight.previous_reference, Some(f.tower));
    assert!(f.outcome.route_preparation_requested);
    // A unit with none of the wind-up or hit-timer columns keeps the attack time it had built up.
    assert_eq!(f.knight.attack_timer_ms, 600);
}

#[test]
fn clearing_the_reference_resets_the_attack_when_the_column_says_so() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.knight.config = TargetingConfig {
        reset_hit_timer_when_no_target: true,
        ..f.knight.config.clone()
    };
    f.knight.reference = Some(f.tower);
    f.knight.attack_timer_ms = 600;
    f.knight.hit_in_progress = true;

    clear_reference(&mut f.knight, &mut f.q, &mut f.outcome);

    assert_eq!(f.knight.attack_timer_ms, 0);
    assert!(!f.knight.hit_in_progress);
}

#[test]
fn wind_up_is_reloaded_when_the_target_is_lost() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.knight.config = TargetingConfig {
        load_first_hit: true,
        ..f.knight.config.clone()
    };
    f.knight.reference = Some(f.tower);
    f.knight.attack_timer_ms = 600;

    clear_reference(&mut f.knight, &mut f.q, &mut f.outcome);

    assert_eq!(f.knight.attack_timer_ms, 0);
    assert_eq!(f.knight.load_timer_ms, 700);
}

#[test]
fn pushback_stops_the_attack() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.knight.reference = Some(f.tower);
    f.movement.pushback_in_flight = 1;

    f.visit();

    assert_eq!(f.q.grid(f.unit).state, MOVING);
    assert_eq!(f.knight.attack_timer_ms, 0);
}

#[test]
fn the_no_attack_flag_clears_the_attack() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.knight.reference = Some(f.tower);
    f.knight.attack_timer_ms = 600;
    f.q.grid_mut(f.unit).flags = bits().no_attack();

    f.visit();

    assert_eq!(f.knight.attack_timer_ms, 0);
    assert_eq!(f.q.grid(f.unit).state, MOVING);
}

#[test]
fn selection_can_be_skipped_once() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.q.grid_mut(f.unit).y = 10000;
    f.knight.skip_selection_next_visit = true;

    f.visit();
    assert_eq!(f.q.selection_calls, 0);
    assert!(!f.knight.skip_selection_next_visit);

    f.visit();
    assert_eq!(f.q.selection_calls, 1);
}

#[test]
fn the_visit_hold_returns_early() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.q.grid_mut(f.unit).y = 10000;
    f.knight.visit_hold_ms = 150;

    f.visit();

    assert_eq!(f.knight.visit_hold_ms, 100);
    assert_eq!(f.q.selection_calls, 0);
}

/// The configured tables already list IGNORE_RANGE_EXTENSION_TO_KEEP_TARGET, so a copy
/// with that tag appended is the configured bits.
#[test]
fn the_ignore_extension_tag_drops_the_keep_extension() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    let bits = bits();
    assert_ne!(bits.ignore_range_extension_to_keep_target(), 0);
    // Range 1200 plus both radii is 2700 from the tower's centre; the unit stands 10 past it, well
    // inside the keep extension of 25.
    let tower_y = f.q.grid(f.tower).y;
    f.q.grid_mut(f.unit).y = tower_y - 2710;
    f.knight.reference = Some(f.tower);
    f.q.selection = None;

    f.visit();
    assert_eq!(f.knight.reference, Some(f.tower), "kept by the extension");

    f.q.grid_mut(f.unit).flags = bits.ignore_range_extension_to_keep_target();
    f.visit();
    assert_eq!(f.knight.reference, None, "the tag drops the extension");
}
