//! The segment tests: the circle and box tests along a segment, the unsigned reach,
//! a building by its square, and the nearest point in thousandths.

use crsim_core::pathfinding::grid_entities::{GridArena, GridEntities};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::index::segment_tests::{
    box_near_segment, circle_near_segment, nearest_point, within_segment,
};

#[test]
fn a_circle_near_the_segment() {
    assert!(circle_near_segment(
        5000, 5000, 500, 0, 0, 10000, 10000, 2000
    ));
    assert!(circle_near_segment(
        5000, 8000, 500, 0, 0, 10000, 10000, 2000
    ));
    assert!(!circle_near_segment(
        5000, 9000, 500, 0, 0, 10000, 10000, 2000
    ));
    assert!(!circle_near_segment(-3000, 0, 500, 0, 0, 10000, 0, 2000));
    assert!(circle_near_segment(12500, 0, 500, 0, 0, 10000, 0, 2000));
    assert!(!circle_near_segment(12600, 0, 500, 0, 0, 10000, 0, 2000));
    assert!(!circle_near_segment(100, 100, 300, 500, 500, 500, 500, 0));
}

#[test]
fn the_reach_is_compared_unsigned() {
    assert!(circle_near_segment(0, 40000, 500, 0, 0, 10000, 0, 46500));
}

#[test]
fn a_box_near_the_segment() {
    assert!(box_near_segment(
        4000, 4000, 6000, 6000, 5000, 5000, 20000, 20000, 0
    ));
    assert!(box_near_segment(
        4000, 4000, 6000, 6000, 0, 0, 10000, 0, 4000
    ));
    assert!(!box_near_segment(
        4000, 4000, 6000, 6000, 0, 0, 10000, 0, 3999
    ));
    assert!(box_near_segment(
        -1000, 3000, 1000, 5000, -10000, 0, 10000, 0, 3000
    ));
    assert!(!box_near_segment(
        -1000, 3000, 1000, 5000, -10000, 0, 10000, 0, 2999
    ));
    assert!(box_near_segment(
        4000, 4000, 6000, 6000, 0, 0, 1000, 0, 5000
    ));
    assert!(!box_near_segment(
        4000, 4000, 6000, 6000, 0, 0, 1000, 0, 4999
    ));
}

#[test]
fn a_building_by_its_square() {
    let mut arena = GridArena::default();
    let square = |x, y| GridEntity {
        x,
        y,
        collision_radius: 1000,
        building: true,
        ..GridEntity::default()
    };
    let building = arena.push(square(5000, 3000));
    assert!(!within_segment(&arena, building, 0, 0, 10000, 0, 1999));
    assert!(within_segment(&arena, building, 0, 0, 10000, 0, 2000));
    let beyond = arena.push(square(5500, 1500));
    assert!(within_segment(&arena, beyond, 0, 0, 4500, 0, 500));
    arena.grid_mut(beyond).building = false;
    assert!(!within_segment(&arena, beyond, 0, 0, 4500, 0, 500));
    let unit = arena.push(GridEntity {
        building: false,
        ..square(5000, 3000)
    });
    assert!(!within_segment(&arena, unit, 0, 0, 10000, 0, 1999));
    assert!(within_segment(&arena, unit, 0, 0, 10000, 0, 2000));
}

#[test]
fn the_nearest_point() {
    assert_eq!(
        nearest_point(3775, 18529, 3269, 22574, 3499, 22000),
        [3344, 21979]
    );
    assert_eq!(nearest_point(0, 0, 1000, 0, -500, 7), [0, 0]);
    assert_eq!(nearest_point(0, 0, 1000, 0, 1500, 7), [1000, 0]);
    assert_eq!(nearest_point(0, 0, 1000, 0, 333, 7), [333, 0]);
    assert_eq!(nearest_point(0, 0, 0, 0, 5, 5), [0, 0]);
    assert_eq!(nearest_point(0, 0, 3, 7, 2, 2), [1, 2]);
}
