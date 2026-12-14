//! The range test: the attack range and the geometric test.

mod pathfinding_target_fixture;

use crsim_core::pathfinding::grid_entities::{EntityRef, GridEntities};
use crsim_core::pathfinding::target::attack_range::{
    attack_range, attack_range_with_radius, min_range,
};
use crsim_core::pathfinding::target::attack_sequence_entry::AttackSequenceEntry;
use crsim_core::pathfinding::target::range_test::{
    range_test, reference_in_range, squared_distance,
};
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use pathfinding_target_fixture::World;

const KNIGHT_RANGE: i32 = 1200;
const KNIGHT_SIGHT_RANGE: i32 = 5500;
const KNIGHT_COLLISION_RADIUS: i32 = 500;

fn set_up() -> (World, TargetingState, EntityRef) {
    let mut w = World::default();
    let mut unit = World::entity("owner", 7, 0, 3500, 10000, KNIGHT_COLLISION_RADIUS);
    unit.state = 1;
    unit.movement_active = true;
    let owner = w.add(unit, None);
    let mut knight = TargetingState::new(
        owner,
        TargetingConfig::for_unit(
            KNIGHT_RANGE,
            KNIGHT_SIGHT_RANGE,
            KNIGHT_COLLISION_RADIUS,
            1200,
            700,
            true,
            false,
        ),
    );
    knight.movement_component_active = true;
    let mut tower = World::entity("PrincessTower_1_1", 5, 1, 3500, 25500, 1000);
    tower.building = true;
    tower.king_candidate = 1;
    tower.targetable = 1;
    let tower = w.add(
        tower,
        Some(TargetingConfig::tower(
            "PrincessTower",
            7500,
            7500,
            1000,
            800,
            0,
            true,
        )),
    );
    (w, knight, tower)
}

#[test]
fn attack_range_includes_the_collision_radius() {
    let (w, knight, _) = set_up();
    assert_eq!(attack_range(&knight, &w), 1700);
    assert_eq!(min_range(&knight), 0);
    assert_eq!(attack_range_with_radius(Some(&knight), &w), 1700);
}

#[test]
fn attack_range_with_radius_needs_the_component() {
    let (w, mut knight, _) = set_up();
    knight.targeting_component_active = false;
    assert_eq!(attack_range_with_radius(Some(&knight), &w), 0);
}

#[test]
fn range_test_uses_the_target_radius() {
    let (w, _, tower) = set_up();
    assert_eq!((1000 + 1700) * (1000 + 1700), 7290000);
    assert_eq!(squared_distance(3500, 25500, 3731, 22854), 7054677);
    assert!(range_test(tower, 3731, 22854, 1700, 0, false, &w));
    assert_eq!(squared_distance(3500, 25500, 3731, 22800), 7343361);
    assert!(!range_test(tower, 3731, 22800, 1700, 0, false, &w));
}

#[test]
fn squared_distance_saturates() {
    assert_eq!(squared_distance(0, 0, 46341, 0), i32::MAX);
    assert_eq!(squared_distance(0, 0, 46340, 0), 46340 * 46340);
}

#[test]
fn reference_in_range_uses_the_owner_position() {
    let (mut w, knight, tower) = set_up();
    w.grid_mut(knight.owner).x = 3731;
    w.grid_mut(knight.owner).y = 22700;
    assert!(!reference_in_range(&knight, tower, 0, &w));
    assert!(!reference_in_range(&knight, tower, 25, &w));
    assert!(reference_in_range(&knight, tower, 500, &w));

    // The 25-unit extension is exactly what keeps a reference that has just slipped out of range.
    w.grid_mut(knight.owner).y = 22800;
    assert!(!reference_in_range(&knight, tower, 0, &w));
    assert!(reference_in_range(&knight, tower, 25, &w));
}

#[test]
fn minimum_range_rejects_close_targets() {
    let (w, mut knight, tower) = set_up();
    knight.config.minimum_range = 3000;
    assert_eq!(min_range(&knight), 3500);
    assert!(!range_test(tower, 3500, 24000, 9000, 3500, false, &w));
    assert!(range_test(tower, 3500, 20000, 9000, 3500, false, &w));
    assert!(!range_test(tower, 3500, 20000, 1700, 3500, false, &w));
}

#[test]
fn inner_only_flag_drops_the_outer_test() {
    let (w, _, tower) = set_up();
    assert!(range_test(tower, 3500, 0, 1700, 3500, true, &w));
    assert!(range_test(tower, 3500, 0, 1700, 0, true, &w));
    assert!(!range_test(tower, 3500, 25500, 1700, 3500, true, &w));
}

#[test]
fn continuous_damage_attacker_walks_closer() {
    let (mut w, mut knight, _) = set_up();
    knight.config.attack_sequence_mode = 1;
    w.grid_mut(knight.owner).state = 1;
    assert_eq!(attack_range(&knight, &w), 1200);
    w.grid_mut(knight.owner).state = 2;
    assert_eq!(attack_range(&knight, &w), 1700);
}

#[test]
fn the_advertised_range_walks_closer() {
    let (mut w, mut knight, _) = set_up();
    knight.config.attack_sequence_mode = 1;
    w.grid_mut(knight.owner).state = 1;
    assert_eq!(attack_range(&knight, &w), 1200, "what the unit stops at");
    assert_eq!(
        attack_range_with_radius(Some(&knight), &w),
        1200,
        "what it advertises"
    );
    w.grid_mut(knight.owner).state = 2;
    assert_eq!(attack_range_with_radius(Some(&knight), &w), 1700);
}

#[test]
fn sequence_step_overrides_the_range() {
    let (w, mut knight, _) = set_up();
    knight.config.attack_sequence_entries = Some(vec![AttackSequenceEntry::new(300, 900, -1, 100)].into());
    knight.attack_sequence_index = 0;
    assert_eq!(attack_range(&knight, &w), 800);
    assert_eq!(min_range(&knight), 1400);
}

#[test]
fn special_load_uses_the_special_range() {
    let (w, mut knight, _) = set_up();
    knight.config.special_range = 4000;
    knight.special_load_pending = true;
    assert_eq!(attack_range(&knight, &w), 4500);
}
