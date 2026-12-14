//! The tower's own answers that need no battle around it: its targeting config, sequence entries,
//! state queries and the cooking host's refusal. Also the arena the combat gate's tests use.

use crate::battle::unit::attack_sequence::AttackSequence;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::pathfinding::entity_flags::EntityFlags;
use crate::pathfinding::grid::tile_map::TileMap;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::target::attack_sequence_entry::AttackSequenceEntry;
use crate::test_support::tables;

use super::{TowerEntity, cooking_host, sequence_entries, targeting_config};

pub const KING: &str = "KingTower";
pub const PRINCESS: &str = "PrincessTower";

/// A world holding two towers of opposite sides, built by the bare constructor: `(world, first, second)`;
/// `None` without the tables.
pub fn tower_world(first: &str, second: &str) -> Option<(BattleWorld, EntityRef, EntityRef)> {
    let (tables, records) = tables()?;
    let tile_map = TileMap::standard_1v1();
    let mut w = BattleWorld::new(tile_map);
    w.flag_bits = EntityFlags::of(tables);
    w.records = Some(records.clone());
    let push =|w: &mut BattleWorld, name: &str, side: i32, y: i32| {
        let data = records.unit(name).expect("tower row");
        let tower = TowerEntity::new(tile_map, w.flag_bits, data, format!("{name}_{side}"), side, 9000, y, 11)
            .expect("tower");
        w.push(Slot::Tower(Box::new(tower)))
    };
    let a = push(&mut w, first, 0, 6500);
    let b = push(&mut w, second, 1, 25500);
    Some((w, a, b))
}

#[test]
fn a_tower_targets_as_a_building_with_its_rows_pace() {
    let Some((_, records)) = tables() else { return };
    let data = records.unit(PRINCESS).expect("row");
    let config = targeting_config(&data);
    assert!(config.is_building);
    assert!(config.attacks_ground && config.attacks_air);
    assert_eq!(config.range, data.range);
    assert_eq!(config.hit_speed, data.hit_speed_ms);
    assert_eq!(config.has_projectile, data.has_projectile());
    assert_eq!(config.attack_sequence_length, data.attack_sequence.order.len() as i32);
}

#[test]
fn a_sequence_without_entries_is_one_entry_without_overrides() {
    let entries = sequence_entries(&AttackSequence::none());
    assert_eq!(entries, vec![AttackSequenceEntry::none()]);
}

#[test]
fn the_state_queries_stand_a_resumed_tower() {
    let Some((mut w, _, top)) = tower_world(PRINCESS, PRINCESS) else { return };
    let queries = w.tower_mut(top).state_queries();
    assert_eq!(queries.team, 1);
    assert!(!queries.may_hold_route);
    assert!(w.tower(top).state_queries.is_some());
}

#[test]
fn a_princess_tower_does_not_cook() {
    let Some((w, tower, _)) = tower_world(PRINCESS, KING) else { return };
    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cooking_host(&w, tower)));
    let payload = refused.expect_err("a princess tower refuses to cook");
    let refusal = payload.downcast_ref::<crsim_tables::Refusal>().expect("a refusal");
    assert!(refusal.to_string().contains("cooks, which only a king tower is modelled to do"));
}

#[test]
fn a_king_tower_is_its_own_cooking_host() {
    let Some((w, _, king)) = tower_world(PRINCESS, KING) else { return };
    assert_eq!(cooking_host(&w, king), king);
}
