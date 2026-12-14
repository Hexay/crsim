//! The first hit after a lock, run through the targeting pass over a SelectionChain on a fresh
//! SpatialIndex, and the multi-target lookup leaving crown towers in place.

mod pathfinding_target_fixture;

use crsim_core::pathfinding::grid::lane_assignment;
use crsim_core::pathfinding::grid::tile_map::TileMap;
use crsim_core::pathfinding::grid_entities::{EntityRef, GridEntities};
use crsim_core::pathfinding::grid_entity_state::{ATTACKING, MOVING};
use crsim_core::pathfinding::index::spatial_index::SpatialIndex;
use crsim_core::pathfinding::r#move::movement_state::MovementState;
use crsim_core::pathfinding::target::selection_chain::{SelectionChain, SelectionChainHost};
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_queries::TICK_MS;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use pathfinding_target_fixture::World;
use pathfinding_target_fixture::forward::forward_target_views;

const ARENA_CELLS_WIDE: i32 = 36;
const ARENA_CELLS_HIGH: i32 = 64;
const RANGE: i32 = 1200;
const SIGHT_RANGE: i32 = 5500;
const COLLISION_RADIUS: i32 = 500;
const HIT_SPEED_MS: i32 = 1200;
const LOAD_TIME_MS: i32 = 700;
const PRINCESS_RADIUS: i32 = 1000;

/// The six crown towers in placement order: name, x, y, side, king.
const TOWERS: [(&str, i32, i32, i32, bool); 6] = [
    ("KingTower_0_0", 9000, 3000, 0, true),
    ("PrincessTower_0_1", 3500, 6500, 0, false),
    ("PrincessTower_0_2", 14500, 6500, 0, false),
    ("KingTower_1_0", 9000, 29000, 1, true),
    ("PrincessTower_1_1", 3500, 25500, 1, false),
    ("PrincessTower_1_2", 14500, 25500, 1, false),
];
const TARGET: (&str, i32, i32, i32, bool) = TOWERS[5];
const STAND_X: i32 = TARGET.1;
const STAND_Y: i32 = TARGET.2 - PRINCESS_RADIUS - RANGE / 2;
const LANE: i32 = 2;

struct Host {
    w: World,
    hit_ticks: Vec<i32>,
    tick: i32,
}

forward_target_views!(Host, w);

impl SelectionChainHost for Host {
    fn hit_sink(
        &mut self,
        _t: &mut TargetingState,
        _target: Option<EntityRef>,
        _sequence_index: i32,
        _extra_targets: i32,
        _last: bool,
    ) -> bool {
        self.hit_ticks.push(self.tick);
        false
    }
}

struct Scene {
    host: Host,
    entities: Vec<EntityRef>,
    index: SpatialIndex,
    state: TargetingState,
    unit: EntityRef,
    movement: MovementState,
    chain: SelectionChain,
}

fn write_scene() -> Scene {
    let arena = TileMap::standard_1v1();
    let mut w = World::default();
    let mut unit = World::entity("owner", 0, 0, STAND_X, STAND_Y, COLLISION_RADIUS);
    unit.lane = LANE;
    unit.state = MOVING;
    unit.movement_active = true;
    unit.targetable = 1;
    let unit_config = TargetingConfig::for_unit(
        RANGE,
        SIGHT_RANGE,
        COLLISION_RADIUS,
        HIT_SPEED_MS,
        LOAD_TIME_MS,
        true,
        false,
    );
    let mut chain = SelectionChain::new(ARENA_CELLS_HIGH);
    let mut entities = Vec::new();
    for (id, &(name, x, y, side, king)) in (1..).zip(TOWERS.iter()) {
        let mut tower = World::entity(
            name,
            id,
            side,
            x,
            y,
            if king { 1400 } else { PRINCESS_RADIUS },
        );
        tower.building = true;
        tower.crown_tower = true;
        tower.king_candidate = i32::from(king);
        tower.lane = lane_assignment::lane_with_tiles(
            arena.width(),
            arena.height(),
            arena.width(),
            x,
            y,
            -1,
            0,
            |c, r| arena.bits(c, r),
        );
        tower.targetable = 1;
        let config = if king {
            TargetingConfig::tower("KingTower", 7000, 7000, 1400, 1000, 500, false)
        } else {
            TargetingConfig::tower("PrincessTower", 7500, 7500, PRINCESS_RADIUS, 800, 0, true)
        };
        let view = w.add(tower, Some(config));
        entities.push(view);
        if side != 0 {
            // The princess towers are the candidates; the king only seeds the selection.
            if king {
                chain.register(view);
                chain.seed = Some(view);
            } else {
                chain.register_tower(view);
            }
        } else {
            chain.register(view);
        }
    }
    unit.id = entities.len() as i32 + 1;
    let unit = w.add(unit, Some(unit_config.clone()));
    entities.push(unit);
    chain.register(unit);
    let mut state = TargetingState::new(unit, unit_config);
    state.movement_component_active = true;
    Scene {
        host: Host {
            w,
            hit_ticks: Vec::new(),
            tick: 0,
        },
        entities,
        index: SpatialIndex::new(ARENA_CELLS_WIDE, ARENA_CELLS_HIGH),
        state,
        unit,
        movement: MovementState::new(),
        chain,
    }
}

impl Scene {
    fn run_tick(&mut self, tick: i32) {
        self.host.tick = tick;
        self.index.rebuild(&self.host, &self.entities);
        self.chain.begin_tick();
        self.chain.visit(
            &mut self.state,
            self.unit,
            Some(&mut self.movement),
            &self.index,
            &mut self.host,
        );
        if self.chain.outcome.resume_requested && self.host.grid(self.unit).state != ATTACKING {
            self.host.grid_mut(self.unit).state = MOVING;
        }
        self.index.clear();
        // The state visit that follows adds one step to the unit's elapsed time.
        self.host.grid_mut(self.unit).delay += TICK_MS;
    }
}

#[test]
fn first_hit_follows_the_lock() {
    let mut s = write_scene();

    let mut lock_tick = -1;
    let mut t = 0;
    while t < 20 && lock_tick < 0 {
        s.run_tick(t);
        if s.host.grid(s.unit).state == ATTACKING {
            lock_tick = t;
        }
        t += 1;
    }
    assert!(
        lock_tick >= 0,
        "the unit locks on within its first 20 ticks"
    );
    let reference = s.state.reference.expect("a reference");
    assert_eq!(s.host.grid(reference).name, TARGET.0);
    assert!(s.host.hit_ticks.is_empty(), "no hit on the lock's tick");

    let first_hit = lock_tick + (HIT_SPEED_MS - LOAD_TIME_MS) / TICK_MS - 1;
    for t in lock_tick + 1..=first_hit {
        s.run_tick(t);
    }

    assert_eq!(first_hit - lock_tick, 9);
    assert_eq!(s.host.hit_ticks, vec![first_hit]);
    assert_eq!(s.host.grid(s.unit).state, ATTACKING);
}

#[test]
fn the_query_leaves_crown_towers_in_place() {
    let mut w = World::default();
    let mut unit = World::entity("wizard", 7, 0, 3500, 10000, 500);
    unit.state = ATTACKING;
    unit.targetable = 1;
    let owner = w.add(unit, None);
    let mut wizard = TargetingState::new(
        owner,
        TargetingConfig::for_unit(5000, 5500, 500, 1800, 1200, true, true),
    );
    // A princess tower and a troop at the same distance either side of the wizard: the tower's
    // bucket comes first, and the selector's query would have moved it last.
    let mut tower = World::entity("PrincessTower_1_1", 5, 1, 1500, 10000, 1000);
    tower.building = true;
    tower.crown_tower = true;
    tower.targetable = 1;
    let tower_view = w.add(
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
    let mut troop = World::entity("troop", 21, 1, 5500, 10000, 500);
    troop.targetable = 1;
    let troop = w.add(
        troop,
        Some(TargetingConfig::for_unit(
            1200, 5500, 500, 1200, 700, true, false,
        )),
    );
    let mut index = SpatialIndex::new(36, 64);
    index.rebuild(&w, &[tower_view, troop, owner]);
    let mut chain = SelectionChain::new(64);
    chain.register(tower_view);
    chain.register(troop);
    wizard.reference = None;

    assert_eq!(
        chain.multi_target(&wizard, 0, false, &index, &mut w),
        Some(tower_view)
    );
}
