//! One damage event reaching a hit-points object: the guards, the amount and the subtraction.

mod pathfinding_combat_damage_fixture;

use crsim_core::pathfinding::combat::damage_application as da;
use crsim_core::pathfinding::combat::damage_queries::StandardDamageQueries;
use crsim_core::pathfinding::combat::damage_result::DamageResult;
use crsim_core::pathfinding::combat::hit_points::HitPoints;
use pathfinding_combat_damage_fixture::Q;

fn damage(hp: &mut HitPoints, amount: i32) -> DamageResult {
    da::damage(hp, amount, 0, 0, 0, &mut StandardDamageQueries)
}

#[test]
fn a_hit_lowers_the_hit_points() {
    let mut hp = HitPoints::new(1000);
    assert_eq!(damage(&mut hp, 202), DamageResult::new(true, 202, false));
    assert_eq!(hp.hit_points, 798);
    assert!(hp.alive());
}

#[test]
fn a_killing_hit_clamps_to_zero() {
    let mut hp = HitPoints::new(1000);
    damage(&mut hp, 900);
    let result = da::damage(&mut hp, 500, 0, 0, -1000, &mut StandardDamageQueries);
    assert!(result.died);
    assert_eq!(
        result.applied, 100,
        "the overkill is not part of what was lost"
    );
    assert_eq!(hp.hit_points, 0);
    assert!(!hp.alive());
    assert_ne!(
        hp.last_hit_heading, 0,
        "the heading of the hit that killed is stored"
    );
}

#[test]
fn an_exact_killing_hit() {
    let mut hp = HitPoints::new(1000);
    assert_eq!(damage(&mut hp, 1000), DamageResult::new(true, 1000, true));
    assert_eq!(hp.hit_points, 0);
}

#[test]
fn a_shield_takes_the_damage_first() {
    let mut hp = HitPoints::new(1000);
    hp.shield = 300;
    assert_eq!(damage(&mut hp, 200), DamageResult::new(true, 200, false));
    assert_eq!(hp.shield, 100);
    assert_eq!(hp.hit_points, 1000);
    // Whatever a breaking shield cannot absorb is lost with it.
    assert_eq!(damage(&mut hp, 400), DamageResult::new(true, 100, false));
    assert_eq!(hp.shield, 0);
    assert_eq!(hp.hit_points, 1000);
}

#[test]
fn damage_below_one_lands_nothing() {
    let mut hp = HitPoints::new(1000);
    assert_eq!(damage(&mut hp, 0), DamageResult::NOTHING);
    assert_eq!(damage(&mut hp, -5), DamageResult::NOTHING);
    assert_eq!(hp.hit_points, 1000);
}

#[test]
fn guarded_targets_take_nothing() {
    let mut hp = HitPoints::new(1000);
    let guards = [
        Q {
            forbidden: true,
            ..Q::default()
        },
        Q {
            immune: true,
            ..Q::default()
        },
        Q {
            untouchable: true,
            ..Q::default()
        },
    ];
    for mut queries in guards {
        assert_eq!(
            da::damage(&mut hp, 202, 0, 0, 0, &mut queries),
            DamageResult::NOTHING
        );
    }
    assert_eq!(hp.hit_points, 1000);
}

#[test]
fn a_held_battle_stops_the_damage() {
    let mut hp = HitPoints::new(1000);
    let mut held = Q {
        held: true,
        ..Q::default()
    };
    let mut ended = Q {
        ended: true,
        ..Q::default()
    };
    assert_eq!(
        da::damage(&mut hp, 202, 0, 0, 0, &mut held),
        DamageResult::NOTHING
    );
    // The subtraction refuses the hit, but the bookkeeping that called it accepts it.
    assert_eq!(
        da::damage(&mut hp, 202, 0, 0, 0, &mut ended),
        DamageResult::ENDED
    );
    assert_eq!(hp.hit_points, 1000);
}

#[test]
fn a_deduped_source_lands_once() {
    let mut hp = HitPoints::new(1000);
    let mut at_tick = Q {
        tick: 7,
        ..Q::default()
    };
    assert!(da::damage(&mut hp, 202, 42, 0, 0, &mut at_tick).landed);
    assert_eq!(hp.dedupe_ids(), [42]);
    assert_eq!(hp.dedupe_tick(42), 7);

    let mut later = Q {
        tick: 9,
        ..Q::default()
    };
    assert_eq!(
        da::damage(&mut hp, 202, 42, 0, 0, &mut later),
        DamageResult::NOTHING
    );
    assert_eq!(hp.hit_points, 798, "the repeat takes nothing");
    assert_eq!(hp.dedupe_tick(42), 9, "only the tick moves on");
}

#[test]
fn the_attackers_percentages_scale() {
    let mut hp = HitPoints::new(1000);
    let mut halved = Q {
        attacker_percent: 50,
        crown_percent: 30,
        ..Q::default()
    };
    let mut against_crown_tower = Q {
        attacker_percent: 50,
        crown_percent: 30,
        crown_tower: true,
        ..Q::default()
    };
    assert_eq!(da::damage(&mut hp, 201, 0, 0, 0, &mut halved).applied, 100);
    assert_eq!(
        da::damage(
            &mut HitPoints::new(1000),
            201,
            0,
            0,
            0,
            &mut against_crown_tower
        )
        .applied,
        30,
        "truncated at each step: 201 -> 100 -> 30"
    );
}

#[test]
fn the_damage_is_floored_at_one() {
    let mut hp = HitPoints::new(1000);
    let mut no_damage = Q {
        modified: Some(0),
        ..Q::default()
    };
    assert_eq!(da::damage(&mut hp, 202, 0, 0, 0, &mut no_damage).applied, 1);
    assert_eq!(hp.hit_points, 999);
}

#[test]
fn the_targets_buffs_may_add_damage() {
    let mut hp = HitPoints::new(1000);
    let mut extra = Q {
        extra: 50,
        ..Q::default()
    };
    assert_eq!(da::damage(&mut hp, 202, 0, 0, 0, &mut extra).applied, 252);
}

#[test]
fn an_already_dead_object_loses_nothing() {
    let mut hp = HitPoints::new(1000);
    damage(&mut hp, 1000);
    assert_eq!(damage(&mut hp, 202), DamageResult::new(true, 0, false));
    assert_eq!(hp.hit_points, 0);
}

/// The reference records the hit points at each count; the arena forbids that alias, so the count is
/// recorded in order with the subtraction it precedes, and the hit points are checked after.
#[test]
fn the_hit_is_counted_before_the_subtraction() {
    let mut hp = HitPoints::new(1000);
    let mut q = Q::default();
    da::damage(&mut hp, 100, 7, 0, 0, &mut q);
    assert_eq!(
        q.events,
        ["counted", "taken 100"],
        "counted before the 100 came off"
    );

    da::damage(&mut hp, 100, 7, 0, 0, &mut q);
    da::damage(
        &mut hp,
        100,
        0,
        0,
        0,
        &mut Q {
            held: true,
            ..Q::default()
        },
    );
    da::damage(
        &mut hp,
        100,
        0,
        0,
        0,
        &mut Q {
            untouchable: true,
            ..Q::default()
        },
    );
    assert_eq!(
        q.events,
        ["counted", "taken 100"],
        "a repeat, a held battle and an untouchable target count nothing"
    );
    assert_eq!(hp.hit_points, 900);

    let mut seen = Vec::new();
    da::over_time(&mut hp, 50, &mut q);
    seen.push(hp.hit_points);
    da::typed_hit(&mut hp, 50, 9, 0, 0, &mut q);
    seen.push(hp.hit_points);
    da::kamikaze_drain(&mut hp, 50, &mut q);
    seen.push(hp.hit_points);
    da::kill(&mut hp, &mut q);
    seen.push(hp.hit_points);
    assert_eq!(
        q.events,
        [
            "counted",
            "taken 100",
            "counted",
            "taken 50",
            "counted",
            "taken 50",
            "counted",
            "taken 50",
            "counted",
            "taken 750"
        ],
        "damage over time, a typed hit, a drain and a kill are counted before they land"
    );
    assert_eq!(seen, [850, 800, 750, 0]);
}
