//! Level scaling: a base stat at a level under the card and the tower rules,
//! and the two getters.

use crsim_core::pathfinding::combat::level_scaling::{damage, hitpoints, scale};
use crsim_core::pathfinding::combat::packed_level;
use crsim_core::pathfinding::combat::rarity_table::RarityTable;
use crsim_core::pathfinding::combat::scaling_globals::ScalingGlobals;
use crsim_core::pathfinding::combat::scaling_mode::ScalingMode;
use crsim_tables::Refusal;

const GLOBALS: ScalingGlobals = ScalingGlobals::standard();
const COMMON: Option<&RarityTable> = Some(&RarityTable::COMMON);

fn level_11() -> i32 {
    packed_level::from_level(11, &RarityTable::COMMON)
}

#[test]
fn the_knight_at_level_eleven() {
    assert_eq!(
        scale(&GLOBALS, 79, level_11(), ScalingMode::CardDamage, COMMON),
        202
    );
    assert_eq!(
        scale(
            &GLOBALS,
            690,
            level_11(),
            ScalingMode::CardHitpoints,
            COMMON
        ),
        1766
    );
}

#[test]
fn the_towers_at_level_eleven() {
    assert_eq!(
        scale(
            &GLOBALS,
            1400,
            level_11(),
            ScalingMode::TowerHitpoints,
            COMMON
        ),
        3052
    );
    assert_eq!(
        scale(
            &GLOBALS,
            2400,
            level_11(),
            ScalingMode::KingHitpoints,
            COMMON
        ),
        4824
    );
    assert_eq!(
        scale(&GLOBALS, 50, level_11(), ScalingMode::TowerDamage, COMMON),
        109
    );
    assert_eq!(
        scale(&GLOBALS, 50, level_11(), ScalingMode::KingDamage, COMMON),
        109
    );
}

#[test]
fn the_card_rule_is_the_iterated_floor() {
    for rarity in RarityTable::PUBLISHED {
        let mut multiplier = 100;
        for steps in 1..rarity.level_count {
            multiplier += multiplier / 10;
            let packed = (rarity.relative_level << 8) | steps;
            assert_eq!(
                scale(
                    &GLOBALS,
                    1000,
                    packed,
                    ScalingMode::CardHitpoints,
                    Some(&rarity)
                ),
                1000 * multiplier / 100,
                "{}, {steps} steps",
                rarity.name
            );
        }
    }
}

#[test]
fn one_step_below_the_first_level() {
    let below_first = packed_level::king(0, &RarityTable::COMMON);
    assert_eq!(packed_level::steps(below_first), -1);
    for mode in [
        ScalingMode::KingHitpoints,
        ScalingMode::KingDamage,
        ScalingMode::TowerHitpoints,
        ScalingMode::TowerDamage,
    ] {
        assert_eq!(
            scale(&GLOBALS, 1234, below_first, mode, COMMON),
            1234,
            "{mode:?}"
        );
    }
    assert_eq!(
        scale(&GLOBALS, 0, below_first, ScalingMode::CardDamage, COMMON),
        0
    );
    let refusal = std::panic::catch_unwind(|| {
        scale(&GLOBALS, 1234, below_first, ScalingMode::CardDamage, COMMON)
    })
    .expect_err("refused");
    let refusal = refusal.downcast_ref::<Refusal>().expect("a Refusal");
    assert!(refusal.message().contains("below its rarity's first level"));
}

#[test]
fn a_kings_level_packs() {
    for level in 1..=16 {
        assert_eq!(
            packed_level::king(level, &RarityTable::COMMON),
            packed_level::from_level(level, &RarityTable::COMMON)
        );
    }
    assert_eq!(packed_level::king(0, &RarityTable::COMMON), 0xff);
    assert!(std::panic::catch_unwind(|| packed_level::king(-1, &RarityTable::COMMON)).is_err());
}

#[test]
fn past_the_last_level_the_table_is_read() {
    assert_eq!(RarityTable::COMMON.multiplier(15), 450);
    assert_eq!(
        scale(&GLOBALS, 1000, 16, ScalingMode::CardHitpoints, COMMON),
        4500
    );
}

/// The tower rule as a floating-point iteration: the early growth up to level 9, then 1.10.
fn iterated_tower(base: i32, level: i32, early: f64) -> i32 {
    let mut multiplier = 100;
    for i in 1..level {
        multiplier = (f64::from(multiplier) * if i < 9 { early } else { 1.10 }) as i32;
    }
    (f64::from(base * multiplier) / 100.0) as i32
}

#[test]
fn the_tower_rule_at_the_published_values() {
    for level in 1..=16 {
        let packed = packed_level::from_level(level, &RarityTable::COMMON);
        let at = |base, mode| scale(&GLOBALS, base, packed, mode, COMMON);
        assert_eq!(
            at(2400, ScalingMode::KingHitpoints),
            iterated_tower(2400, level, 1.07),
            "king hit points at level {level}"
        );
        assert_eq!(
            at(1400, ScalingMode::TowerHitpoints),
            iterated_tower(1400, level, 1.08),
            "princess hit points at level {level}"
        );
        assert_eq!(
            at(50, ScalingMode::KingDamage),
            iterated_tower(50, level, 1.08),
            "king damage at level {level}"
        );
        assert_eq!(
            at(50, ScalingMode::TowerDamage),
            iterated_tower(50, level, 1.08),
            "princess damage at level {level}"
        );
    }
}

#[test]
fn the_base_comes_back_unscaled() {
    let rare = Some(&RarityTable::RARE);
    assert_eq!(
        scale(&GLOBALS, 123, 0x200, ScalingMode::CardDamage, rare),
        123,
        "step 0"
    );
    assert_eq!(
        scale(&GLOBALS, 123, level_11(), ScalingMode::None, COMMON),
        123,
        "no mode"
    );
    assert_eq!(
        scale(&GLOBALS, 123, level_11(), ScalingMode::CardDamage, None),
        123,
        "card mode without a rarity compounds by nothing"
    );
}

#[test]
fn the_cap_moves_with_the_rarity() {
    assert_eq!(
        scale(&GLOBALS, 2400, level_11(), ScalingMode::KingHitpoints, None),
        4824
    );
    let rare = Some(&RarityTable::RARE);
    assert_eq!(
        scale(&GLOBALS, 1400, 0x20a, ScalingMode::TowerHitpoints, rare),
        3164
    );
}

#[test]
fn the_edges_of_the_compounding() {
    assert_eq!(
        scale(&GLOBALS, 1, 100, ScalingMode::TowerHitpoints, COMMON),
        11247
    );
    assert_eq!(
        scale(&GLOBALS, 7, 100, ScalingMode::KingHitpoints, COMMON),
        72711
    );
    assert_eq!(
        scale(&GLOBALS, 1, 127, ScalingMode::TowerHitpoints, COMMON),
        147394,
        "the multiplier passes 100000 on the way"
    );
    assert_eq!(
        scale(&GLOBALS, 7, 127, ScalingMode::KingHitpoints, COMMON),
        952751
    );
    assert_eq!(
        scale(&GLOBALS, 1400, 0x80, ScalingMode::TowerHitpoints, COMMON),
        1400,
        "a signed low byte below zero takes no step"
    );
}

#[test]
fn the_hit_points_getter() {
    let l = level_11();
    assert_eq!(
        hitpoints(&GLOBALS, 2400, l, COMMON, true, false),
        4824,
        "king tower"
    );
    assert_eq!(
        hitpoints(&GLOBALS, 1400, l, COMMON, false, true),
        3052,
        "princess tower"
    );
    assert_eq!(
        hitpoints(&GLOBALS, 690, l, COMMON, false, false),
        1766,
        "a card"
    );
}

#[test]
fn the_damage_getter() {
    let l = level_11();
    let p45 = || 45;
    let p0 = || 0;
    assert_eq!(
        damage(&GLOBALS, 50, l, COMMON, true, false, None),
        109,
        "king tower"
    );
    assert_eq!(
        damage(&GLOBALS, 50, l, COMMON, false, true, None),
        109,
        "princess tower"
    );
    assert_eq!(
        damage(&GLOBALS, 79, l, COMMON, false, false, None),
        202,
        "a card"
    );
    assert_eq!(
        damage(&GLOBALS, 79, l, COMMON, false, false, Some(&p45)),
        202,
        "a card with damage of its own ignores its projectile"
    );
    assert_eq!(
        damage(&GLOBALS, 0, l, COMMON, false, false, Some(&p45)),
        45,
        "no damage of its own: the projectile's"
    );
    assert_eq!(
        damage(&GLOBALS, 0, l, COMMON, false, false, Some(&p0)),
        0,
        "a projectile without damage leaves the card's zero"
    );
    assert_eq!(
        damage(&GLOBALS, 0, l, COMMON, false, false, None),
        0,
        "no projectile"
    );
}
