//! The row statics of BuffComponentTest; its other cases deploy a Knight on a Standard1v1Battle.

use crate::battle::data::row_reader;
use crate::battle::unit::buff_component::{crown_tower_damage, damage_per_second};
use crate::pathfinding::combat::packed_level;
use crate::test_support::records;

const LEVEL_11: i32 = 10;

/// Poison at level 11 deals 92 a second, and a crown tower 21 a hit (the test's written columns).
#[test]
fn damage_over_time() {
    let Some(records) = records() else { return };
    let mut poison = (*records.buff("Poison").expect("Poison")).clone();
    poison.damage_per_second = 36;
    poison.hit_frequency = 1000;
    poison.crown_tower_damage_percent = -78;
    poison.crown_tower_damage_per_hit = 0;
    poison.rarity = row_reader::rarity("Common").expect("Common");
    let level = packed_level::pack(LEVEL_11, &poison.rarity);
    assert_eq!(damage_per_second(&poison, level), 92);
    assert_eq!(crown_tower_damage(&poison, level), 21);
}
