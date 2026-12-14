//! The reference validator: whether a unit may keep or take a target.

mod pathfinding_target_fixture;

use crsim_core::pathfinding::grid_entities::{EntityRef, GridEntities};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::target::reference_validator::{MODE_TAKE, shared_validate, validate};
use crsim_core::pathfinding::target::target_view::{Acceptance, TargetViews};
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use crsim_core::pathfinding::target::validator_queries::StandardValidatorQueries;
use pathfinding_target_fixture::{World, bits, no_tables};

struct Fixture {
    w: World,
    knight: TargetingState,
    enemy_tower: EntityRef,
    friendly_tower: EntityRef,
}

fn entity(name: &str, id: i32, side: i32, x: i32, y: i32) -> GridEntity {
    GridEntity {
        flag_bits: bits(),
        ..World::entity(name, id, side, x, y, 1000)
    }
}

fn tower(w: &mut World, name: &str, id: i32, side: i32, x: i32, y: i32) -> EntityRef {
    let mut e = entity(name, id, side, x, y);
    e.building = true;
    e.king_candidate = 1;
    e.targetable = 1;
    w.add(
        e,
        Some(TargetingConfig::tower(
            "PrincessTower",
            7500,
            7500,
            1000,
            800,
            0,
            true,
        )),
    )
}

fn plain() -> TargetingConfig {
    TargetingConfig::for_unit(500, 5000, 500, 1000, 500, true, false)
}

fn balloon(w: &mut World, config: TargetingConfig) -> EntityRef {
    let mut e = entity("Balloon", 9, 1, 3500, 12000);
    e.air = true;
    e.targetable = 1;
    w.add(e, Some(config))
}

fn set_up() -> Fixture {
    let mut w = World::default();
    let mut unit = entity("owner", 7, 0, 3500, 10000);
    unit.collision_radius = 500;
    unit.targetable = 1;
    unit.state = 1;
    let config = TargetingConfig::for_unit(1200, 5500, 500, 1200, 700, true, false);
    let owner = w.add(unit, Some(config.clone()));
    let mut knight = TargetingState::new(owner, config);
    knight.movement_component_active = true;
    let enemy_tower = tower(&mut w, "PrincessTower_1_1", 5, 1, 3500, 25500);
    let friendly_tower = tower(&mut w, "PrincessTower_0_1", 2, 0, 3500, 6500);
    Fixture {
        w,
        knight,
        enemy_tower,
        friendly_tower,
    }
}

impl Fixture {
    fn take(&self, target: EntityRef) -> bool {
        validate(
            &self.knight,
            Some(target),
            MODE_TAKE,
            &self.w,
            &StandardValidatorQueries,
        )
    }
}

#[test]
fn team_decides_first() {
    if no_tables() {
        return;
    }
    let f = set_up();
    assert!(f.take(f.enemy_tower));
    assert!(!f.take(f.friendly_tower));
}

#[test]
fn null_and_self_are_refused() {
    if no_tables() {
        return;
    }
    let f = set_up();
    assert!(!validate(
        &f.knight,
        None,
        MODE_TAKE,
        &f.w,
        &StandardValidatorQueries
    ));
    assert!(!f.take(f.knight.owner));
}

#[test]
fn alive_check_and_its_bypass() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    let tower = f.enemy_tower;
    f.w.grid_mut(tower).alive = false;
    f.w.grid_mut(tower).king_candidate = 0;
    assert!(!f.take(tower));

    f.knight.alive_check_bypass = true;
    assert!(f.take(tower));

    // The same tower filling its side's king slot: the bypass keeps it dead too.
    f.w.grid_mut(tower).king_candidate = 1;
    assert!(f.take(tower));
    f.knight.alive_check_bypass = false;
    assert!(!f.take(tower));
    f.knight.alive_check_bypass = true;
    f.w.grid_mut(tower).alive = true;
    assert!(f.take(tower));
}

#[test]
fn untargetable_is_refused() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.w.grid_mut(f.enemy_tower).flags = bits().untargetable();
    assert!(!f.take(f.enemy_tower));
}

#[test]
fn hit_list_refuses_dash_and_special_attackers() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.knight.hit_target_ids.push(f.w.grid(f.enemy_tower).id);
    assert!(f.take(f.enemy_tower));

    f.knight.config.dash_count = 1;
    assert!(!f.take(f.enemy_tower));
}

#[test]
fn air_and_ground_pairing() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    let air_target = balloon(&mut f.w, plain());
    assert!(!f.take(air_target));

    f.knight.config.attacks_air = true;
    f.knight.config.attacks_ground = false;
    assert!(f.take(air_target));
    assert!(!f.take(f.enemy_tower));
}

#[test]
fn air_only_gate_opens_only_the_first_building_check() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    let air_target = balloon(&mut f.w, plain());
    f.knight.config.attacks_air = true;
    f.knight.config.attacks_ground = false;
    f.knight.config.target_only_buildings = true;

    // The gate passes the building filter, but a non-tower must still advertise itself.
    assert!(!f.take(air_target));

    let advertised = balloon(
        &mut f.w,
        TargetingConfig {
            building_target: true,
            ..plain()
        },
    );
    assert!(f.take(advertised));
}

#[test]
fn building_filter_refuses_troops() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    let mut troop = entity("Archer", 9, 1, 3500, 12000);
    troop.targetable = 1;
    let troop_target = f.w.add(
        troop,
        Some(TargetingConfig::for_unit(
            5000, 5500, 500, 1000, 500, true, true,
        )),
    );
    f.knight.config.target_only_buildings = true;
    assert!(!f.take(troop_target));
    assert!(f.take(f.enemy_tower));
}

#[test]
fn troop_and_tower_filters() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.knight.config.target_only_troops = true;
    assert!(!f.take(f.enemy_tower));

    f.knight.config = TargetingConfig {
        do_not_target_towers: true,
        ..TargetingConfig::for_unit(1200, 5500, 500, 1200, 700, true, false)
    };
    assert!(!f.take(f.enemy_tower));
}

#[test]
fn the_tower_rules_read_the_entity_answer() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    let mut spawner = entity("Spawner_1_1", 9, 1, 3500, 20_000);
    spawner.building = true;
    spawner.targetable = 1;
    let target = f.w.add(
        spawner,
        Some(TargetingConfig::tower(
            "SpawnerHut",
            7500,
            7500,
            1000,
            800,
            0,
            true,
        )),
    );
    assert!(f.w.view(target).summoner_tower_column());

    f.knight.config.do_not_target_towers = true;

    f.w.view_mut(target).summoner_tower_entity = false;
    assert!(f.take(target), "the entity does not count itself a tower");

    f.w.view_mut(target).summoner_tower_entity = true;
    assert!(!f.take(target), "the entity counts itself a tower");
}

#[test]
fn the_acceptance_flag_reaches_the_target() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    let target = f.enemy_tower;
    f.w.view_mut(target).acceptance = Acceptance::Host;
    let q = &StandardValidatorQueries;

    shared_validate(&f.knight, Some(target), false, false, true, true, &f.w, q);
    assert_eq!(*f.w.flags_seen.borrow(), vec![true]);

    f.w.flags_seen.borrow_mut().clear();
    shared_validate(&f.knight, Some(target), false, false, false, true, &f.w, q);
    assert_eq!(*f.w.flags_seen.borrow(), vec![false]);
}

#[test]
fn final_step_needs_a_hit_point_object() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    let tower = f.enemy_tower;
    f.w.view_mut(tower).hit_points_present = false;
    assert!(!f.take(tower));

    f.w.view_mut(tower).hit_points_present = true;
    f.w.view_mut(tower).set_accepts_attacker(false);
    assert!(!f.take(tower));
}
