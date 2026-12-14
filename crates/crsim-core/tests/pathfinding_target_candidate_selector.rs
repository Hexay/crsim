//! The candidate selector: which of the entities around a unit it takes.

mod pathfinding_target_fixture;

use crsim_core::pathfinding::grid_entities::{EntityRef, GridEntities};
use crsim_core::pathfinding::grid_entity_state::{DASHING, JUMPING, MOVING};
use crsim_core::pathfinding::target::candidate_selector::select;
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_outcome::TargetingOutcome;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use pathfinding_target_fixture::{Validate, World, bits, no_tables};

struct Fixture {
    w: World,
    knight: TargetingState,
    outcome: TargetingOutcome,
}

fn troop(w: &mut World, name: &str, id: i32, side: i32, x: i32, y: i32, radius: i32) -> EntityRef {
    let mut e = World::entity(name, id, side, x, y, radius);
    e.flag_bits = bits();
    e.targetable = 1;
    w.add(
        e,
        Some(TargetingConfig::for_unit(
            500, 5000, radius, 1000, 500, true, false,
        )),
    )
}

fn tower(w: &mut World, name: &str, id: i32, x: i32, y: i32, king: bool) -> EntityRef {
    let mut e = World::entity(name, id, 1, x, y, if king { 1400 } else { 1000 });
    e.flag_bits = bits();
    e.building = true;
    e.crown_tower = true;
    e.king_candidate = i32::from(king);
    e.targetable = 1;
    let config = if king {
        TargetingConfig::tower("KingTower", 7000, 7000, 1400, 1000, 500, false)
    } else {
        TargetingConfig::tower("PrincessTower", 7500, 7500, 1000, 800, 0, true)
    };
    w.add(e, Some(config))
}

fn set_up() -> Fixture {
    let mut w = World::default();
    let mut unit = World::entity("owner", 7, 0, 3500, 10000, 500);
    unit.flag_bits = bits();
    unit.state = MOVING;
    unit.targetable = 1;
    let owner = w.add(unit, None);
    let mut knight = TargetingState::new(
        owner,
        TargetingConfig::for_unit(1200, 5500, 500, 1200, 700, true, false),
    );
    knight.movement_component_active = true;
    w.views[owner.index()].config = Some(knight.config.clone());
    w.default_target = Some(tower(&mut w, "PrincessTower_1_1", 5, 3500, 25500, false));
    Fixture {
        w,
        knight,
        outcome: TargetingOutcome::default(),
    }
}

impl Fixture {
    fn select(&mut self) {
        select(
            &mut self.knight,
            false,
            false,
            &mut self.w,
            &mut self.outcome,
        );
    }
}

#[test]
fn empty_reach_falls_back_to_the_default() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.select();
    assert_eq!(f.knight.reference, f.w.default_target);
    assert!(f.outcome.route_preparation_requested);
    assert_eq!(f.w.released, 1);
}

#[test]
fn a_troop_in_sight_wins() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    let enemy = troop(&mut f.w, "Archer", 9, 1, 3500, 13000, 500);
    f.w.around.push(enemy);
    f.select();
    assert_eq!(f.knight.reference, Some(enemy));
}

#[test]
fn the_nearer_candidate_wins() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    let far = troop(&mut f.w, "Archer", 9, 1, 3500, 14000, 500);
    let near = troop(&mut f.w, "Goblin", 10, 1, 3500, 12000, 500);
    f.w.around.extend([far, near]);
    f.select();
    assert_eq!(f.knight.reference, Some(near));
}

#[test]
fn crown_towers_are_noticed_further_away() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.w.grid_mut(f.knight.owner).x = 9000;
    f.w.grid_mut(f.knight.owner).y = 20000;
    let king = tower(&mut f.w, "KingTower_1_0", 4, 9000, 29000, true);
    f.w.around.push(king);
    f.w.default_target = None;
    // 9000 away: beyond the 7400 of radius and sight, inside the 9400 the crown-tower bonus adds.
    f.select();
    assert_eq!(f.knight.reference, Some(king));
}

#[test]
fn friendly_candidates_are_skipped() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    let friend = troop(&mut f.w, "Friend", 9, 0, 3500, 11000, 500);
    f.w.around.extend([friend, f.knight.owner]);
    f.select();
    assert_eq!(f.knight.reference, f.w.default_target);
}

#[test]
fn the_three_early_exits() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    let enemy = troop(&mut f.w, "Archer", 9, 1, 3500, 13000, 500);
    f.w.around.push(enemy);
    let owner = f.knight.owner;

    f.w.grid_mut(owner).flags = bits().lock_target();
    f.select();
    assert_eq!(f.knight.reference, None);

    f.w.grid_mut(owner).flags = 0;
    f.w.grid_mut(owner).state = DASHING;
    f.select();
    assert_eq!(f.knight.reference, None);

    f.w.grid_mut(owner).state = JUMPING;
    f.select();
    assert_eq!(f.knight.reference, None);

    f.w.grid_mut(owner).state = MOVING;
    f.select();
    assert_eq!(f.knight.reference, Some(enemy));
}

#[test]
fn a_locking_buff_keeps_the_reference() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    let held = troop(&mut f.w, "Archer", 9, 1, 3500, 13000, 500);
    f.knight.reference = Some(held);
    f.knight.target_locking_buffs = 1;
    let goblin = troop(&mut f.w, "Goblin", 10, 1, 3500, 10500, 500);
    f.w.around.push(goblin);
    f.select();
    assert_eq!(f.knight.reference, Some(held));
}

#[test]
fn building_attackers_prefer_buildings() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.knight.config.target_only_buildings = false;
    let building = tower(&mut f.w, "Cannon", 11, 3500, 14000, false);
    let nearer = troop(&mut f.w, "Goblin", 10, 1, 3500, 11000, 500);
    f.w.around.extend([nearer, building]);

    f.select();
    assert_eq!(f.knight.reference, Some(nearer));

    f.knight.reference = None;
    f.knight.config.target_only_buildings = true;
    f.select();
    assert_eq!(f.knight.reference, Some(building));
}

#[test]
fn hidden_candidates_are_skipped() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    let enemy = troop(&mut f.w, "Archer", 9, 1, 3500, 13000, 500);
    f.w.views[enemy.index()].hidden_countdown_ms = 500;
    f.w.around.push(enemy);
    f.select();
    assert_eq!(f.knight.reference, f.w.default_target);
}

#[test]
fn the_retention_gate_keeps_the_reference() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    let held = troop(&mut f.w, "Archer", 9, 1, 3500, 30000, 500);
    f.knight.reference = Some(held);
    f.knight.route_leads_away = true;
    f.select();
    assert_eq!(f.knight.reference, Some(held));
}

#[test]
fn the_query_radius_is_the_sight_reach() {
    if no_tables() {
        return;
    }
    let mut f = set_up();
    f.w.validate = Validate::Always(false);
    f.w.default_target = None;
    f.select();
    assert_eq!(f.w.radii, vec![2000 + 5500 + 500]);
}
