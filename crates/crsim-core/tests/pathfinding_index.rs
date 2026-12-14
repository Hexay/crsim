//! The spatial index (first half): sizing, membership, the candidate query, the
//! pool, the segment, centre and box queries, and a rebuild. The rest is in pathfinding_index_order.

mod index_fixture;

use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena, GridEntities};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::index::spatial_index::{RESULT_LIST_POOL_SIZE, SpatialIndex};
use crsim_core::pathfinding::index::spatial_query::SpatialQuery;
use index_fixture::{ARENA_CELLS_HIGH, ARENA_CELLS_WIDE, name, set_up};

fn query(index: &SpatialIndex, arena: &GridArena, q: SpatialQuery) -> Vec<EntityRef> {
    index.query(arena, q).expect("a free result list")
}

#[test]
fn a_negative_radius_is_not_an_empty_answer() {
    let s = set_up();
    let found = query(
        &s.index,
        &s.arena,
        SpatialQuery::new(3500, 10_000, -100, 0, false, false, 0, -1),
    );
    assert_eq!(found, [s.unit]);
    s.index.release(Some(&found));
    let none = query(
        &s.index,
        &s.arena,
        SpatialQuery::new(3950, 10_000, -100, 0, false, false, 0, -1),
    );
    assert!(none.is_empty());
}

#[test]
fn centre_query_measures_centre_to_centre() {
    let s = set_up();
    let (i, a) = (&s.index, &s.arena);
    let beyond = i.centre_query(a, 14500, 21499, 4000, |_| true).unwrap();
    assert!(!beyond.contains(&s.princess_bottom_right));
    i.release(Some(&beyond));
    let on_the_edge = i.centre_query(a, 14500, 21500, 4000, |_| true).unwrap();
    assert!(
        !on_the_edge.contains(&s.princess_bottom_right),
        "strictly within"
    );
    i.release(Some(&on_the_edge));
    let inside = i.centre_query(a, 14500, 21501, 4000, |_| true).unwrap();
    assert_eq!(inside, [s.princess_bottom_right]);
    i.release(Some(&inside));
    let filtered = i.centre_query(a, 14500, 21501, 4000, |_| false).unwrap();
    assert!(filtered.is_empty(), "the filter refuses it");
    i.release(Some(&filtered));
}

#[test]
fn dimensions_of_the_standard_arena() {
    let dimensions = SpatialIndex::dimensions(ARENA_CELLS_WIDE, ARENA_CELLS_HIGH);
    assert_eq!(dimensions.wide, 18);
    assert_eq!(dimensions.high, 32);
}

#[test]
fn candidate_query_order() {
    let s = set_up();
    let radius = 2000 + 5500 + 500;
    let found = query(
        &s.index,
        &s.arena,
        SpatialQuery::target_candidates(3500, 10000, radius),
    );
    assert_eq!(found, [s.princess_top_left, s.unit, s.king_top]);
}

#[test]
fn collision_radius_extends_the_reach() {
    let s = set_up();
    let reach = query(
        &s.index,
        &s.arena,
        SpatialQuery::target_candidates(3500, 10000, 2600),
    );
    assert!(reach.contains(&s.princess_top_left));
    let short = query(
        &s.index,
        &s.arena,
        SpatialQuery::target_candidates(3500, 10000, 2400),
    );
    assert!(!short.contains(&s.princess_top_left));
}

#[test]
fn radius_below_one_is_not_indexed() {
    let mut s = set_up();
    let ghost = s.arena.push(GridEntity {
        name: "ghost".to_string(),
        id: 8,
        x: 3500,
        y: 10000,
        collision_radius: 0,
        ..GridEntity::default()
    });
    s.index.rebuild(&s.arena, &[ghost, s.unit]);
    let found = query(
        &s.index,
        &s.arena,
        SpatialQuery::target_candidates(3500, 10000, 8000),
    );
    assert_eq!(found, [s.unit]);
}

#[test]
fn team_exclusion_drops_matching_entities() {
    let s = set_up();
    let team = SpatialIndex::team(&s.arena, s.unit);
    let exclude_top_side = SpatialQuery::new(3500, 10000, 8000, 0, true, false, 0, team);
    assert!(query(&s.index, &s.arena, exclude_top_side).is_empty());
}

#[test]
fn type_mask_filters_by_type() {
    let mut s = set_up();
    s.arena.grid_mut(s.unit).entity_type = 3;
    let only_type_three = SpatialQuery::new(3500, 10000, 8000, 0, true, false, 1 << 3, -1);
    assert_eq!(query(&s.index, &s.arena, only_type_three), [s.unit]);
}

#[test]
fn negative_radius_answers_empty() {
    let s = set_up();
    let found = query(
        &s.index,
        &s.arena,
        SpatialQuery::target_candidates(3500, 10000, -2000),
    );
    assert!(found.is_empty());
}

#[test]
fn list_query_orders_crown_towers_last() {
    let s = set_up();
    let all = s.index.list_query(&s.arena, true).unwrap();
    assert_eq!(all.len(), 7);
    let mut kings = all[5..7].to_vec();
    kings.sort();
    assert_eq!(kings, [s.king_top, s.king_bottom]);
    let mut rest = all[0..5].to_vec();
    rest.sort();
    let mut expected = vec![
        s.princess_top_left,
        s.princess_top_right,
        s.princess_bottom_left,
        s.princess_bottom_right,
        s.unit,
    ];
    expected.sort();
    assert_eq!(rest, expected);
}

#[test]
fn clear_empties_the_index() {
    let mut s = set_up();
    s.index.clear();
    let found = query(
        &s.index,
        &s.arena,
        SpatialQuery::target_candidates(3500, 10000, 8000),
    );
    assert!(found.is_empty());
}

#[test]
fn result_list_pool_is_bounded() {
    let s = set_up();
    let q = SpatialQuery::target_candidates(3500, 10000, 8000);
    for _ in 0..RESULT_LIST_POOL_SIZE {
        assert!(s.index.query(&s.arena, q).is_some());
    }
    assert!(s.index.query(&s.arena, q).is_none());
    s.index.release(Some(&[]));
    assert!(s.index.query(&s.arena, q).is_some());
}

#[test]
fn segment_query_tests_each_entity_once() {
    let s = set_up();
    let mut tested = Vec::new();
    let found = s
        .index
        .segment_query(3500, 6500, 3500, 10000, 2000, |entity| {
            tested.push(name(&s.arena, entity));
            s.arena.grid(entity).building
        })
        .unwrap();
    assert_eq!(found, [s.princess_top_left]);
    assert_eq!(tested, ["PrincessTower_0_1", "owner"]);
    for _ in 1..RESULT_LIST_POOL_SIZE {
        assert!(s.index.segment_query(0, 0, 0, 0, 0, |_| true).is_some());
    }
    assert!(s.index.segment_query(0, 0, 0, 0, 0, |_| true).is_none());
}

#[test]
fn the_box_query() {
    let mut s = set_up();
    let building = |a: &GridArena, e: EntityRef| a.grid(e).building;
    assert_eq!(
        s.index.box_query(&s.arena, 3500, 8000, 600, 1000, |_| true),
        [s.princess_top_left]
    );
    assert!(
        s.index
            .box_query(&s.arena, 3500, 8000, 600, 1000, |e| !building(&s.arena, e))
            .is_empty()
    );
    // Over the corner of the tower's square: the square overlaps it, the circle would not.
    assert_eq!(
        s.index.box_query(&s.arena, 4700, 7700, 300, 300, |_| true),
        [s.princess_top_left]
    );

    s.arena.grid_mut(s.unit).y = 9400;
    s.index.rebuild(&s.arena, &[s.princess_top_left, s.unit]);
    assert_eq!(
        s.index.box_query(&s.arena, 3500, 8000, 600, 1000, |_| true),
        [s.princess_top_left, s.unit]
    );
    assert_eq!(
        s.index
            .box_query(&s.arena, 3500, 8000, 600, 1000, |e| e == s.unit),
        [s.unit]
    );
    for _ in 0..RESULT_LIST_POOL_SIZE + 1 {
        s.index.box_query(&s.arena, 3500, 8000, 600, 1000, |_| true);
    }
    assert!(
        s.index
            .query(&s.arena, SpatialQuery::target_candidates(3500, 8000, 100))
            .is_some()
    );
}

#[test]
fn a_rebuild_forgets_the_tick_before() {
    let mut s = set_up();
    let other = s.arena.push(GridEntity {
        name: "other".to_string(),
        id: 8,
        side: 1,
        x: 15_000,
        y: 15_000,
        collision_radius: 500,
        movement_active: true,
        ..GridEntity::default()
    });
    s.index.rebuild(&s.arena, &[s.king_top, other]);
    let where_it_stood = query(
        &s.index,
        &s.arena,
        SpatialQuery::new(3500, 10_000, 1000, 0, false, false, 0, -1),
    );
    assert!(
        where_it_stood.is_empty(),
        "nothing is left where the unit stood"
    );
    s.index.release(Some(&where_it_stood));
    let everything = s.index.list_query(&s.arena, false).unwrap();
    assert_eq!(everything, [s.king_top, other]);
    s.index.release(Some(&everything));

    s.index.clear();
    assert!(!s.index.populated());
    let none = s.index.list_query(&s.arena, false).unwrap();
    assert!(none.is_empty());
    s.index.release(Some(&none));
}
