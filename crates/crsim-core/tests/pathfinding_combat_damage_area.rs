//! The area damage's collection and sharing rules, one at a time.

use crsim_core::pathfinding::combat::area_damage::{self, Area, Chain, Queries};
use crsim_core::pathfinding::combat::damage_result::DamageResult;
use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena, GridEntities};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::target::target_view::{TargetView, TargetViews};
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use crsim_core::pathfinding::target::validator_queries::StandardValidatorQueries;

/// Kind of a projectile, the area's owner here.
const PROJECTILE: i32 = 4;

#[derive(Default)]
struct World {
    arena: GridArena,
    views: Vec<TargetView>,
}

impl GridEntities for World {
    fn grid(&self, entity: EntityRef) -> &GridEntity {
        self.arena.grid(entity)
    }

    fn grid_mut(&mut self, entity: EntityRef) -> &mut GridEntity {
        self.arena.grid_mut(entity)
    }
}

impl TargetViews for World {
    fn view(&self, entity: EntityRef) -> &TargetView {
        &self.views[entity.index()]
    }

    fn view_mut(&mut self, entity: EntityRef) -> &mut TargetView {
        &mut self.views[entity.index()]
    }
}

/// What each victim was dealt, in the order it was dealt.
#[derive(Default)]
struct Dealt(Vec<(String, i32)>);

impl Queries<World> for Dealt {
    fn damage(
        &mut self,
        w: &mut World,
        victim: EntityRef,
        damage: i32,
        _hit_id: i32,
    ) -> DamageResult {
        self.0.push((w.grid(victim).name.clone(), damage));
        DamageResult::new(true, damage, false)
    }
}

struct Fixture {
    w: World,
    owner: TargetingState,
    dealt: Dealt,
}

impl Fixture {
    fn new() -> Fixture {
        let mut w = World::default();
        let owner = add(
            &mut w,
            GridEntity {
                name: "proj".to_string(),
                entity_type: PROJECTILE,
                side: 0,
                ..GridEntity::default()
            },
            None,
        );
        Fixture {
            w,
            owner: TargetingState::new(owner, TargetingConfig::default()),
            dealt: Dealt::default(),
        }
    }

    fn unit(&mut self, name: &str, side: i32, x: i32, y: i32) -> EntityRef {
        let e = GridEntity {
            name: name.to_string(),
            side,
            x,
            y,
            collision_radius: 500,
            targetable: 1,
            ..GridEntity::default()
        };
        let config = TargetingConfig::for_unit(1200, 5500, 500, 1200, 700, true, false);
        let view = add(&mut self.w, e, Some(config));
        self.w.view_mut(view).hit_points_present = true;
        view
    }

    fn tower(&mut self, name: &str, side: i32, x: i32, y: i32, king: bool) -> EntityRef {
        let e = GridEntity {
            name: name.to_string(),
            side,
            x,
            y,
            collision_radius: 1000,
            building: true,
            crown_tower: true,
            king_candidate: i32::from(king),
            targetable: 1,
            ..GridEntity::default()
        };
        let config = TargetingConfig::tower("Tower", 7000, 7000, 1000, 1000, 0, !king);
        let view = add(&mut self.w, e, Some(config));
        self.w.view_mut(view).hit_points_present = true;
        self.w.view_mut(view).crown_tower_target = true;
        view
    }

    fn victims(
        &mut self,
        area: &Area,
        chain: Option<&mut Chain>,
        entities: &[EntityRef],
    ) -> Vec<String> {
        let outcome = area_damage::damage_chained(
            &mut self.w,
            &self.owner,
            entities,
            area,
            chain,
            &StandardValidatorQueries,
            &mut self.dealt,
        );
        outcome
            .victims
            .iter()
            .map(|&v| self.w.grid(v).name.clone())
            .collect()
    }

    fn damage(&mut self, area: &Area, entities: &[EntityRef]) -> Vec<String> {
        self.victims(area, None, entities)
    }
}

fn add(w: &mut World, entity: GridEntity, config: Option<TargetingConfig>) -> EntityRef {
    let handle = w.arena.push(entity);
    w.views.push(TargetView::new(handle, config));
    handle
}

fn area(radius: i32, limit: i32, own_side: bool, split: bool) -> Area {
    Area::new(0, 0, radius, 100, 30, 1, limit, own_side, true, true, split)
}

#[test]
fn the_own_side_is_spared_unless_asked() {
    let mut f = Fixture::new();
    let friend = f.unit("friend", 0, 100, 0);
    let enemy = f.unit("enemy", 1, -100, 0);
    assert_eq!(
        f.damage(&area(1500, 0, false, false), &[friend, enemy]),
        ["enemy"]
    );
    assert_eq!(
        f.damage(&area(1500, 0, true, false), &[friend, enemy]),
        ["friend", "enemy"]
    );
}

#[test]
fn a_chain_shares_its_circle_and_its_ids() {
    let mut f = Fixture::new();
    let inside = f.unit("inside", 1, 1000, 0);
    f.w.grid_mut(inside).id = 5000001;
    let outside = f.unit("outside", 1, -1000, 0);
    f.w.grid_mut(outside).id = 5000002;
    // The chain's circle, around (2000, 0) with a radius of 1500, holds the first unit only.
    let mut chain = Chain {
        x: 2000,
        y: 0,
        radius: 1500,
        hit_ids: Vec::new(),
    };
    let first = f.victims(
        &area(1500, 0, false, false),
        Some(&mut chain),
        &[inside, outside],
    );
    assert_eq!(first, ["inside"]);
    assert_eq!(chain.hit_ids, [5000001]);
    // A second area of the same chain finds the first unit's id listed and passes it over.
    let second = f.victims(
        &area(1500, 0, false, false),
        Some(&mut chain),
        &[inside, outside],
    );
    assert!(second.is_empty());
}

#[test]
fn a_unit_counts_its_own_radius() {
    let mut f = Fixture::new();
    // Radius 1500 plus the unit's 500: a centre at 1999 is inside, one at 2000 is not.
    let near = f.unit("near", 1, 1999, 0);
    assert_eq!(f.damage(&area(1500, 0, false, false), &[near]).len(), 1);
    let far = f.unit("far", 1, 2000, 0);
    assert!(f.damage(&area(1500, 0, false, false), &[far]).is_empty());
}

#[test]
fn a_building_counts_its_square() {
    let mut f = Fixture::new();
    // The tower's square spans 1000 either side of its centre: its edge at 2499 is 1499 away.
    let inside = f.tower("in", 1, 2499, 0, false);
    assert_eq!(f.damage(&area(1500, 0, false, false), &[inside]).len(), 1);
    let out = f.tower("out", 1, 2500, 0, false);
    assert!(f.damage(&area(1500, 0, false, false), &[out]).is_empty());
}

#[test]
fn a_crown_tower_takes_the_tower_damage() {
    let mut f = Fixture::new();
    let troop = f.unit("troop", 1, 0, 0);
    let tower = f.tower("tower", 1, 0, 0, false);
    f.damage(&area(3000, 0, false, false), &[troop, tower]);
    assert!(f.dealt.0.contains(&("troop".to_string(), 100)));
    assert!(f.dealt.0.contains(&("tower".to_string(), 30)));
}

#[test]
fn one_tower_slot_entity_per_area() {
    let mut f = Fixture::new();
    let king = f.tower("king", 1, 0, 0, true);
    let second = f.tower("second", 1, 0, 0, true);
    let princess = f.tower("princess", 1, 0, 0, false);
    assert_eq!(
        f.damage(&area(3000, 0, false, false), &[king, second, princess]),
        ["king", "princess"]
    );
}

#[test]
fn the_limit_and_the_split() {
    let mut f = Fixture::new();
    let a = f.unit("a", 1, 0, 0);
    let b = f.unit("b", 1, 0, 0);
    let c = f.unit("c", 1, 0, 0);
    assert_eq!(
        f.damage(&area(1500, 2, false, false), &[a, b, c]),
        ["a", "b"]
    );

    f.dealt.0.clear();
    f.damage(&area(1500, 0, false, true), &[a, b, c]);
    // 100 over three is 33 and a third, rounded up to 34.
    let values: Vec<i32> = f.dealt.0.iter().map(|(_, v)| *v).collect();
    assert_eq!(values, [34, 34, 34]);
}

#[test]
fn the_air_gate() {
    let mut f = Fixture::new();
    let flyer = f.unit("flyer", 1, 0, 0);
    f.w.grid_mut(flyer).air = true;
    let walker = f.unit("walker", 1, 0, 0);
    assert_eq!(
        f.damage(
            &Area::new(0, 0, 1500, 100, 100, 1, 0, false, false, true, false),
            &[flyer, walker]
        ),
        ["walker"]
    );
}
