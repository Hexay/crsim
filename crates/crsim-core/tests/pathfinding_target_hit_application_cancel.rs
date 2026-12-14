//! The hit application, second half: the long-distance cancel, the let-through,
//! the wind-up kept after a miss and the forbidden attack.

mod pathfinding_target_fixture;

use crsim_core::pathfinding::target::targeting_globals::TargetingGlobals;
use pathfinding_target_fixture::hits::set_up;

#[test]
fn a_target_too_far_away_is_missed() {
    let mut f = set_up();
    // The attack range is 1700, the published allowance 1500 more; 3300 is past both.
    let nothing_landed = f.apply_at(3300);
    assert!(nothing_landed);
    assert!(f.q.dealt.is_empty());
    assert!(f.t.hit_started, "the hit still counts as started");
    assert_eq!(f.t.load_timer_ms, 700, "an ordinary unit reloads even so");
}

#[test]
fn only_a_hit_not_cancelled_is_let_through() {
    let mut f = set_up();
    f.apply(Some(f.target));
    assert_eq!(f.q.allowed, 1);
    f.apply_at(3300);
    assert_eq!(f.q.allowed, 1, "a hit cancelled for distance");
    f.apply(None);
    assert_eq!(f.q.allowed, 2, "a hit on nothing");
    f.t.config.is_building = true;
    f.apply_at(30000);
    assert_eq!(f.q.allowed, 3, "a building, which never cancels");
    f.q.forbidden = true;
    f.apply(Some(f.target));
    assert_eq!(f.q.allowed, 3, "a forbidden attack");
}

#[test]
fn a_target_inside_the_allowance_is_hit() {
    let mut f = set_up();
    assert!(!f.apply_at(3200));
    assert_eq!(f.q.dealt.len(), 1);
}

#[test]
fn a_building_never_cancels() {
    let mut f = set_up();
    f.t.config.is_building = true;
    assert!(!f.apply_at(30000));
    assert_eq!(f.q.dealt.len(), 1);
}

#[test]
fn a_dasher_immune_after_its_dash_never_cancels() {
    let mut f = set_up();
    f.t.config.dash_cooldown = 800;
    f.t.config.dash_immune_to_damage_time = 100;
    assert!(!f.apply_at(30000));
    assert_eq!(f.q.dealt.len(), 1);
    f.t.config.dash_immune_to_damage_time = 0;
    assert!(f.apply_at(30000));
    assert_eq!(f.q.dealt.len(), 1);
}

#[test]
fn a_missed_wind_up_first_hit_keeps_the_load() {
    let mut f = set_up();
    f.t.config.load_first_hit = true;
    f.t.globals = TargetingGlobals {
        load_first_hit_keep_loaded_after_discard: true,
        ..TargetingGlobals::standard_1v1()
    };
    let nothing_landed = f.apply_at(3300);
    assert!(nothing_landed);
    assert_eq!(f.t.load_timer_ms, 150, "the countdown is not reloaded");
    assert!(f.t.hit_started, "the hit still counts as started");
}

#[test]
fn a_forbidden_attack_is_discarded() {
    let mut f = set_up();
    f.q.forbidden = true;
    assert!(f.apply(Some(f.target)));
    assert!(f.t.hit_started, "the flag is raised before the guard");
    assert_eq!(f.t.load_timer_ms, 150, "nothing after the guard runs");
    assert!(f.q.dealt.is_empty());
}
