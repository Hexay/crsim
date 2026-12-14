//! The combat leaves: hit points, packed levels, the rarity table, the scaling globals and
//! healing; level scaling is in pathfinding_combat_scaling.

mod common;

use common::caught;
use crsim_core::pathfinding::combat::healing;
use crsim_core::pathfinding::combat::hit_points::HitPoints;
use crsim_core::pathfinding::combat::packed_level;
use crsim_core::pathfinding::combat::rarity_table::RarityTable;
use crsim_core::pathfinding::combat::scaling_globals::{Percentages, ScalingGlobals};
use crsim_core::pathfinding::combat::scaling_mode::ScalingMode;

#[test]
fn created_at_the_maximum() {
    let hp = HitPoints::new(3052);
    assert_eq!(hp.hit_points, 3052);
    assert_eq!(hp.maximum, 3052);
    assert_eq!(hp.team_pool(0), 3052);
    assert_eq!(hp.team_pool(1), 3052);
    assert_eq!(hp.last_hit_heading, 0);
    assert_eq!(hp.shield, 0);
    assert_eq!(hp.shield_maximum, 0);
    assert!(hp.dedupe_ids().is_empty());
}

#[test]
fn a_non_positive_maximum_is_refused() {
    assert!(caught(|| HitPoints::new(0)).is_none());
}

#[test]
fn the_alive_test() {
    let mut hp = HitPoints::new(10);
    assert!(hp.alive());
    assert!(HitPoints::alive_of(Some(&hp)));
    hp.hit_points = 1;
    assert!(hp.alive());
    hp.hit_points = 0;
    assert!(!hp.alive());
    hp.hit_points = -5;
    assert!(!hp.alive());
    assert!(HitPoints::alive_of(None));
}

#[test]
fn the_removal_test() {
    let mut hp = HitPoints::new(10);
    assert!(!HitPoints::removable(false, Some(&hp)));
    assert!(HitPoints::removable(true, Some(&hp)));
    hp.hit_points = 0;
    assert!(HitPoints::removable(false, Some(&hp)));
    assert!(!HitPoints::removable(false, None), "no object, no request");
    assert!(HitPoints::removable(true, None), "no object, requested");
}

#[test]
fn the_dedupe_list() {
    let mut hp = HitPoints::new(10);
    assert!(!hp.is_dedupe_listed(7));
    hp.list_dedupe(7, 120);
    hp.list_dedupe(9, 121);
    assert!(hp.is_dedupe_listed(7));
    assert_eq!(hp.dedupe_ids(), [7, 9]);
    assert_eq!(hp.dedupe_tick(7), 120);
    hp.refresh_dedupe(7, 130);
    assert_eq!(hp.dedupe_tick(7), 130);
    assert_eq!(hp.dedupe_tick(9), 121);
    assert!(caught(|| hp.dedupe_tick(8)).is_none());
}

#[test]
fn the_team_pools() {
    let mut hp = HitPoints::new(10);
    hp.set_team_pool(1, 4);
    assert_eq!(hp.team_pool(0), 10);
    assert_eq!(hp.team_pool(1), 4);
}

#[test]
fn the_decay() {
    let lives = [
        [824, 30000, 137, 602],
        [322, 30000, 53, 608],
        [529, 30000, 88, 602],
        [207, 30000, 34, 609],
        [847, 29000, 146, 581],
        [1313, 10000, 656, 201],
    ];
    for [maximum, lifetime, step, last_visit] in lives {
        let mut hp = HitPoints::new(maximum);
        hp.decay_step = HitPoints::decay_step(maximum, lifetime);
        assert_eq!(hp.decay_step, step, "step for {maximum}");
        let mut visits = 1;
        while !hp.decay() {
            visits += 1;
        }
        assert_eq!(visits, last_visit, "visits for {maximum}");
        assert_eq!(hp.hit_points, 0);
        assert_eq!(hp.decay_carry, 0);
    }
    assert_eq!(HitPoints::decay_step(824, 0), 0, "no lifetime");
}

#[test]
fn the_decay_carries() {
    let mut hp = HitPoints::new(824);
    hp.decay_step = 137;
    assert!(!hp.decay());
    assert_eq!((hp.hit_points, hp.decay_carry), (823, 37));
    hp.decay();
    assert_eq!((hp.hit_points, hp.decay_carry), (822, 74));
    hp.decay();
    assert_eq!((hp.hit_points, hp.decay_carry), (820, 11));
}

#[test]
fn a_level_is_rebased_on_the_rarity() {
    assert_eq!(packed_level::from_level(11, &RarityTable::COMMON), 10);
    assert_eq!(packed_level::from_level(11, &RarityTable::RARE), 0x208);
    assert_eq!(packed_level::from_level(11, &RarityTable::EPIC), 0x505);
    assert_eq!(packed_level::from_level(11, &RarityTable::LEGENDARY), 0x802);
    assert_eq!(packed_level::from_level(11, &RarityTable::CHAMPION), 0xa00);
    assert_eq!(packed_level::from_level(1, &RarityTable::COMMON), 0);
}

#[test]
fn a_level_below_the_first_is_floored() {
    assert_eq!(packed_level::from_level(2, &RarityTable::LEGENDARY), 0x800);
    assert_eq!(packed_level::steps(0x800), 0);
}

#[test]
fn a_packed_level_is_rebased() {
    assert_eq!(
        packed_level::pack(0x208, &RarityTable::RARE),
        0x208,
        "same rarity"
    );
    assert_eq!(
        packed_level::pack(0x208, &RarityTable::COMMON),
        10,
        "to Common"
    );
    assert_eq!(
        packed_level::pack(0x503, &RarityTable::RARE),
        0x206,
        "Epic to Rare"
    );
}

#[test]
fn the_fields_read_back() {
    assert_eq!(packed_level::steps(0x208), 8);
    assert_eq!(packed_level::relative_level(0x208), 2);
    assert_eq!(packed_level::level(0x208), 11);
    assert_eq!(packed_level::level(10), 11);
    assert_eq!(packed_level::steps(0x80), -128, "the low byte is signed");
}

#[test]
fn a_level_below_one_is_refused() {
    assert!(caught(|| packed_level::from_level(0, &RarityTable::COMMON)).is_none());
}

#[test]
fn every_rarity_ends_at_sixteen() {
    for rarity in RarityTable::PUBLISHED {
        assert_eq!(
            rarity.relative_level + rarity.level_count,
            16,
            "{}",
            rarity.name
        );
        assert_eq!(rarity.power_level_multiplier[0], 110, "{}", rarity.name);
        assert!(rarity.power_level_multiplier.len() as i32 >= rarity.level_count - 1);
    }
    let first = |r: RarityTable| r.first_level();
    assert_eq!(first(RarityTable::COMMON), 1);
    assert_eq!(first(RarityTable::RARE), 3);
    assert_eq!(first(RarityTable::EPIC), 6);
    assert_eq!(first(RarityTable::LEGENDARY), 9);
    assert_eq!(first(RarityTable::CHAMPION), 11);
    assert_eq!(first(RarityTable::EXPERIMENTAL), 9);
}

#[test]
fn the_multiplier_within_and_past_the_table() {
    assert_eq!(RarityTable::COMMON.multiplier(0), 110);
    assert_eq!(RarityTable::COMMON.multiplier(9), 256, "ten steps up");
    assert_eq!(RarityTable::COMMON.multiplier(18), 600, "the last entry");
    assert_eq!(RarityTable::CHAMPION.multiplier(8), 233, "the last entry");
    assert_eq!(RarityTable::COMMON.multiplier(19), 655);
    assert_eq!(RarityTable::COMMON.multiplier(20), 720);
    assert_eq!(RarityTable::COMMON.multiplier(25), 1158);
    assert_eq!(RarityTable::CHAMPION.multiplier(9), 256);
    assert_eq!(RarityTable::CHAMPION.multiplier(15), 449);
    assert!(caught(|| RarityTable::COMMON.multiplier(-1)).is_none());
}

#[test]
fn the_published_scaling_values() {
    let globals = ScalingGlobals::standard();
    let p = |per_level, at_cap, after_cap| Percentages {
        per_level,
        at_cap,
        after_cap,
    };
    assert_eq!(globals.tower_scaling_start_exp_level, 9);
    assert_eq!(
        globals.percentages(ScalingMode::KingHitpoints),
        p(7, 10, 10)
    );
    assert_eq!(globals.percentages(ScalingMode::KingDamage), p(8, 10, 10));
    assert_eq!(
        globals.percentages(ScalingMode::TowerHitpoints),
        p(8, 10, 10)
    );
    assert_eq!(globals.percentages(ScalingMode::TowerDamage), p(8, 10, 10));
    for mode in [
        ScalingMode::None,
        ScalingMode::CardDamage,
        ScalingMode::CardHitpoints,
    ] {
        assert_eq!(globals.percentages(mode), p(0, 0, 0), "{mode:?}");
    }
}

fn hit_points(current: i32, maximum: i32, shield: i32, shield_maximum: i32) -> HitPoints {
    let mut hp = HitPoints::new(1);
    hp.hit_points = current;
    hp.maximum = maximum;
    hp.shield = shield;
    hp.shield_maximum = shield_maximum;
    hp
}

#[test]
fn worked_heals() {
    let cases = [
        [600, 1000, 0, 0, 120, 0, 720, 0],
        [1, 1000, 0, 0, 499, 0, 500, 0],
        [900, 1000, 0, 0, 400, 0, 1000, 0],
        [300, 1000, 100, 400, 1000, 0, 300, 400],
        [900, 1000, 0, 0, 1000, 150, 1500, 0],
        [1000, 1000, 0, 0, 100, 50, 500, 0],
    ];
    for c in cases {
        let mut hp = hit_points(c[0], c[1], c[2], c[3]);
        healing::heal(&mut hp, c[4], c[5], false);
        assert_eq!([hp.hit_points, hp.shield], [c[6], c[7]]);
    }
    let mut king = hit_points(900, 1000, 0, 0);
    healing::heal(&mut king, 400, 0, true);
    assert_eq!(
        king.hit_points, 999,
        "a king tower never heals back to full"
    );
}
