//! The target priority and the targeting globals.

mod pathfinding_target_fixture;

use crsim_core::pathfinding::grid_entities::EntityRef;
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::target::target_priority::{ORDINARY, PREFERRED, priority};
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_globals::TargetingGlobals;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use pathfinding_target_fixture::{Validate, World};

fn building_only_attacker(w: &mut World) -> TargetingState {
    let owner = w.add(GridEntity::default(), None);
    TargetingState::new(
        owner,
        TargetingConfig {
            target_only_buildings: true,
            ..TargetingConfig::for_unit(1200, 7500, 750, 1500, 1000, true, false)
        },
    )
}

fn troop(w: &mut World, building_target: bool) -> EntityRef {
    // Every ordinary entity answers the flag the priority rule asks before it reads the column.
    let entity = GridEntity {
        targetable: 1,
        ..GridEntity::default()
    };
    w.add(
        entity,
        Some(TargetingConfig {
            building_target,
            ..TargetingConfig::for_unit(1200, 5500, 500, 1200, 700, true, false)
        }),
    )
}

fn no_buffs() -> World {
    World {
        validate: Validate::Always(true),
        ..World::default()
    }
}

#[test]
fn prefers_a_building() {
    let mut w = no_buffs();
    let t = building_only_attacker(&mut w);
    let building = w.add(
        GridEntity {
            building: true,
            ..GridEntity::default()
        },
        Some(TargetingConfig::tower(
            "tower", 7500, 7500, 1000, 800, 0, true,
        )),
    );
    assert_eq!(priority(&t, building, &w), PREFERRED);
}

#[test]
fn prefers_a_troop_marked_as_a_building_target() {
    let mut w = no_buffs();
    let t = building_only_attacker(&mut w);
    let marked = troop(&mut w, true);
    assert_eq!(priority(&t, marked, &w), PREFERRED);
}

#[test]
fn does_not_prefer_an_ordinary_troop() {
    let mut w = no_buffs();
    let t = building_only_attacker(&mut w);
    let ordinary = troop(&mut w, false);
    assert_eq!(priority(&t, ordinary, &w), ORDINARY);
}

#[test]
fn standard_switches_are_published_values() {
    let globals = TargetingGlobals::standard_1v1();
    assert_eq!(globals.range_extension_to_keep_target, 25);
    assert_eq!(globals.attack_finish_time_ms, 250);
    assert!(globals.preserve_target_if_hit_started);
    assert!(globals.current_target_ignores_pending_damage);
    assert!(globals.compare_using_hit_started);
    assert!(globals.clear_special_load_on_reference_loss);
    assert!(globals.load_first_hit_reset_timer_when_zapped);
    assert!(globals.load_first_hit_reset_timer_after_attack);
    assert!(globals.load_first_hit_keep_loaded_after_discard);
    assert_eq!(globals.pending_damage_ignore_if_duration_less, 600);
}
