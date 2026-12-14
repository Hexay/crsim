//! The hit application, first half: what a hit writes back into the attacker, its
//! buff, attack action and charge (the long-distance cancel is in
//! pathfinding_target_hit_application_cancel.rs).

mod pathfinding_target_fixture;

use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use pathfinding_target_fixture::hits::set_up;

#[test]
fn a_hit_is_recorded_on_the_attacker_and_lands() {
    let mut f = set_up();
    f.t.last_reference_y = 2000;
    let nothing_landed = f.apply(Some(f.target));
    assert!(!nothing_landed);
    assert!(f.t.hit_started);
    assert_eq!(f.t.load_timer_ms, 700);
    assert_eq!(f.t.special_charge_timer_ms, 1, "one hit counted");
    assert_eq!(f.t.attack_block_timer_ms, 0, "no stop time after an attack");
    assert!(!f.t.special_load_pending);
    assert_eq!(
        f.q.dealt,
        vec!["target 202 1 0 2000"],
        "the damage at the owner's level, with the first hit id and the hit's direction"
    );
}

#[test]
fn a_loaded_special_hit_clears_the_charge() {
    let mut f = set_up();
    f.t.special_load_pending = true;
    f.t.special_charge_timer_ms = 3;
    // A loaded special attack is fought at the special range, which this unit does not have, so
    // the target has to stand at the owner's feet to be hit at all.
    f.apply_at(0);
    assert_eq!(
        f.t.special_charge_timer_ms, 0,
        "a special hit clears the count"
    );
    assert!(!f.t.special_load_pending);
    assert_eq!(
        f.q.dealt.len(),
        1,
        "the special damage, which this unit answers as its own"
    );
}

#[test]
fn a_stop_time_blocks_the_next_attack() {
    let mut f = set_up();
    f.t.config.stop_time_after_attack = 300;
    f.apply(Some(f.target));
    assert_eq!(f.t.attack_block_timer_ms, 300);
}

#[test]
fn a_charging_unit_does_not_count_hits() {
    let mut f = set_up();
    f.t.config.special_charge_time = 2000;
    f.t.special_charge_timer_ms = 400;
    f.apply(Some(f.target));
    assert_eq!(f.t.special_charge_timer_ms, 400);
}

#[test]
fn the_buff_on_damage_follows_a_landed_direct_hit() {
    let mut f = set_up();
    f.apply(Some(f.target));
    assert_eq!(f.q.buffed, vec!["target"], "after the damage");
    f.q.buffed.clear();
    f.apply_at(3300);
    assert!(f.q.buffed.is_empty(), "a hit cancelled for distance");
    f.t.config.has_projectile = true;
    f.apply(Some(f.target));
    assert!(
        f.q.buffed.is_empty(),
        "a unit that fires hands its hit to the projectile"
    );
}

#[test]
fn the_attack_action_follows_every_hit_not_cancelled() {
    let mut f = set_up();
    f.apply(Some(f.target));
    assert_eq!(f.q.order, vec!["damage", "buff", "attack action on target"]);
    f.q.order.clear();
    f.apply_at(3300);
    assert!(f.q.order.is_empty(), "a hit cancelled for distance");
    f.q.order.clear();
    f.apply(None);
    assert_eq!(
        f.q.order,
        vec!["buff", "attack action on none"],
        "a hit on nothing hands no cause"
    );
    f.t.config.has_projectile = true;
    f.q.order.clear();
    f.apply(Some(f.target));
    assert_eq!(
        f.q.order,
        vec!["launch", "attack action on target"],
        "at the launch"
    );
}

#[test]
fn a_projectile_unit_deals_nothing_directly() {
    let mut f = set_up();
    f.t.config.has_projectile = true;
    assert!(!f.apply(Some(f.target)));
    assert_eq!(
        f.t.load_timer_ms, 700,
        "the attacker's own bookkeeping still runs"
    );
    assert!(f.q.dealt.is_empty());
}

#[test]
fn a_hit_without_a_target_touches_nothing() {
    let mut f = set_up();
    assert!(!f.apply(None));
    assert!(f.t.hit_started);
    assert!(f.q.dealt.is_empty());
}

#[test]
fn a_charged_hit_deals_its_charged_damage() {
    let mut f = set_up();
    f.t.last_reference_y = 2000;
    f.q.charge = 10080;
    f.apply(Some(f.target));
    assert_eq!(f.q.dealt, vec!["target 783 1 0 2000"]);
    assert_eq!(f.q.resets, 1);
}

#[test]
fn a_half_charged_hit_resets_the_charge() {
    let mut f = set_up();
    f.t.last_reference_y = 2000;
    f.q.charge = 5000;
    f.apply(Some(f.target));
    assert_eq!(f.q.dealt, vec!["target 202 1 0 2000"]);
    assert_eq!(f.q.resets, 1);
}

#[test]
fn a_row_that_keeps_charging_keeps_the_charge() {
    let mut f = set_up();
    f.t.last_reference_y = 2000;
    f.t.config = TargetingConfig {
        keep_charging_after_attack: true,
        ..f.t.config.clone()
    };
    f.q.charge = 10000;
    f.apply(Some(f.target));
    assert_eq!(f.q.dealt, vec!["target 783 1 0 2000"]);
    assert_eq!(f.q.resets, 0);
}

#[test]
fn a_unit_without_a_charge_is_untouched() {
    let mut f = set_up();
    f.t.last_reference_y = 2000;
    f.apply(Some(f.target));
    assert_eq!(f.q.dealt, vec!["target 202 1 0 2000"]);
    assert_eq!(f.q.resets, 0);
}
