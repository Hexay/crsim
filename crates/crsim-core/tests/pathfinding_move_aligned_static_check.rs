//! Pathfinding/move: the aligned static check, on hand cases.

use crsim_core::pathfinding::grid_entities::GridArena;
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::r#move::aligned_static_check;

fn entity(x: i32, y: i32, height: i32, has_movement_component: bool) -> GridEntity {
    GridEntity {
        x,
        y,
        z: height,
        movement_component: has_movement_component,
        movement_active: has_movement_component,
        ..GridEntity::default()
    }
}

#[test]
fn one_aligned_static_entity_is_not_enough() {
    let mut arena = GridArena::default();
    let owner = arena.push(entity(3500, 10000, 0, true));
    let a = arena.push(entity(3500, 10800, 0, false));
    let b = arena.push(entity(2900, 10000, 0, false));
    assert_eq!(aligned_static_check::answer(&arena, owner, &[a], 0), 0);
    assert_eq!(aligned_static_check::answer(&arena, owner, &[a, b], 0), 1);
}

#[test]
fn an_extra_grid_object_counts_as_an_aligned_static_entity() {
    let mut arena = GridArena::default();
    let owner = arena.push(entity(3500, 10000, 0, true));
    let a = arena.push(entity(3500, 10800, 0, false));
    assert_eq!(aligned_static_check::answer(&arena, owner, &[a], 1), 1);
    assert_eq!(aligned_static_check::answer(&arena, owner, &[], 1), 0);
    assert_eq!(aligned_static_check::answer(&arena, owner, &[], 2), 1);
}

#[test]
fn an_entity_with_an_inactive_movement_component_is_not_static() {
    let mut arena = GridArena::default();
    let owner = arena.push(entity(3500, 10000, 0, true));
    let waiting = arena.push(GridEntity {
        movement_active: false,
        ..entity(3500, 10800, 0, true)
    });
    let other = arena.push(entity(2900, 10000, 0, false));
    assert_eq!(
        aligned_static_check::answer(&arena, owner, &[waiting, other], 0),
        0
    );
}
