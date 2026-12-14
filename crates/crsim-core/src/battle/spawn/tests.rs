//! The spawn cases: passability, the children's places and a row's perform.

use std::sync::Arc;

use super::spawn_object::SpawnObject;
use super::spawn_perform::{self, PerformWorld};
use super::spawn_row::SpawnRow;
use super::{spawn_passable, spawn_placement};
use crate::battle::action::action_ref::{ActionRef, TreeId};
use crate::battle::action::battle_action::ActionId;
use crate::battle::action::functions::IntSupplier;
use crate::battle::battle_entity::KIND_CHARACTER;
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::unit::unit_data::UnitData;
use crate::pathfinding::grid::tile_map::TileMap;
use crate::pathfinding::grid_entities::EntityRef;
use crate::test_support::records;

#[test]
fn passable_on_the_arena() {
    let arena = TileMap::standard_1v1();
    assert!(spawn_passable::passable(arena, 3500, 21500, 500));
    assert!(!spawn_passable::passable(arena, 9000, 16000, 500), "the river");
    assert!(!spawn_passable::passable(arena, 0, 21500, 500), "the left edge");
    assert!(!spawn_passable::passable(arena, 18000, 21500, 500), "the right edge");
}

#[test]
fn placement_one_child() {
    let arena = TileMap::standard_1v1();
    let passable = |px, py| spawn_passable::passable(arena, px, py, 500);
    assert_eq!(spawn_placement::position(3000, 21500, 0, 1, true, 0, &passable), vec![3000, 21500]);
    assert_eq!(spawn_placement::position(9000, 16000, 0, 1, true, 0, &passable), vec![9001, 16000]);
}

#[test]
fn placement_ring() {
    let never = |_: i32, _: i32| -> bool { unreachable!("a ring asks no passability") };
    let placed: Vec<String> = (0..4)
        .map(|child| {
            let at = spawn_placement::position(9000, 20000, child, 4, false, 1000, &never);
            format!("{},{}", at[0], at[1])
        })
        .collect();
    assert_eq!(placed, ["9000,19000", "8000,20000", "9000,21000", "10000,20000"]);
}

#[test]
fn placement_several_without_a_radius() {
    let refused = std::panic::catch_unwind(|| {
        spawn_placement::position(9000, 20000, 0, 2, false, 0, &|_: i32, _: i32| true)
    });
    let payload = refused.expect_err("refused");
    assert!(payload.downcast_ref::<crsim_tables::Refusal>().is_some());
}

/// A game object as columns; `id` stands in for object identity.
struct TestObject {
    v: [i32; 7],
    id: u32,
}

impl SpawnObject for TestObject {
    fn x(&self) -> i32 {
        self.v[0]
    }
    fn y(&self) -> i32 {
        self.v[1]
    }
    fn side(&self) -> i32 {
        self.v[2]
    }
    fn kind(&self) -> i32 { self.v[3] }
    fn is_character(&self) -> bool {
        self.v[4] == 1
    }
    fn prestige(&self) -> i32 {
        if self.v[3] == KIND_CHARACTER { self.v[5] } else { self.v[6] }
    }
    fn packed_level(&self) -> i32 { 0 }
    fn entity(&self) -> Option<EntityRef> {
        Some(EntityRef(self.id))
    }
}

struct TestWorld {
    placed: [i32; 2],
    searched: Vec<[i32; 2]>,
}

impl PerformWorld for TestWorld {
    fn place(&mut self, x: i32, y: i32) -> Vec<i32> {
        self.searched.push([x, y]);
        self.placed.to_vec()
    }
    fn get_as_int(&mut self, expression: &IntSupplier) -> i32 {
        match expression {
            IntSupplier::Const(v) => *v,
            _ => unreachable!("the test's expressions are constants"),
        }
    }
}

const ME: ActionRef = ActionRef { tree: TreeId(0), id: ActionId(0) };

/// A row of the tables renamed (UnitData has no builder; only the name is read).
fn unit(records: &BattleRecords, name: &str) -> Arc<UnitData> {
    let base = records.unit("Knight").expect("Knight");
    Arc::new(UnitData { name: name.to_owned(), ..(*base).clone() })
}

#[test]
fn perform_relative_location() {
    let Some(records) = records() else { return };
    let mut row = SpawnRow::builder(unit(records, "C1"));
    row.to_location = true;
    row.relative_x = -1;
    let bottom = TestObject { v: [3500, 21500, 0, 3, 0, 0, 0], id: 1 };
    let top = TestObject { v: [14500, 10500, 1, 3, 0, 0, 0], id: 2 };
    let mut world = TestWorld { placed: [0, 0], searched: vec![] };
    let mut args = |row: &SpawnRow, o: &TestObject| {
        spawn_perform::arguments(ME, row, o, Some(o), false, false, &mut world)
    };
    assert_eq!(args(&row, &bottom).x, 4000);
    assert_eq!(args(&row, &top).x, 14000);
    let mut down = row.clone();
    down.relative_x = 0;
    down.relative_y = 1;
    assert_eq!(args(&down, &bottom).y, 22000);
    assert_eq!(args(&down, &top).y, 10000);
}
