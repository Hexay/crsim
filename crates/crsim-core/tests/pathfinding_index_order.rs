//! The spatial index (second half): bucket visiting order to the edges, more than 64
//! slots, an entity put in twice, a query nested in a centre query's filter, and the row limit.

mod index_fixture;

use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena, GridEntities};
use crsim_core::pathfinding::index::spatial_index::{BUCKET_UNITS, SpatialIndex};
use crsim_core::pathfinding::index::spatial_query::SpatialQuery;
use index_fixture::{ARENA_CELLS_WIDE, at_bucket, name, on_bucket_corner, set_up};

fn everything(x: i32, y: i32, radius: i32, exclude_team: i32) -> SpatialQuery {
    SpatialQuery::new(x, y, radius, 0, false, false, 0, exclude_team)
}

#[test]
fn a_query_visits_the_filled_buckets_in_order_to_the_edges() {
    let mut s = set_up();
    let a = &mut s.arena;
    let last_row_first_column = at_bucket(a, 11, 0, 31);
    let middle_row_first_column = at_bucket(a, 12, 0, 5);
    let first_row_first_column = at_bucket(a, 13, 0, 0);
    let last_row_last_column = at_bucket(a, 14, 17, 31);
    let first_row_last_column = at_bucket(a, 15, 17, 0);
    let middle = at_bucket(a, 16, 9, 16);
    s.index.rebuild(
        &s.arena,
        &[
            last_row_last_column,
            middle,
            last_row_first_column,
            first_row_last_column,
            middle_row_first_column,
            first_row_first_column,
        ],
    );
    let expected = [
        first_row_first_column,
        middle_row_first_column,
        last_row_first_column,
        middle,
        first_row_last_column,
        last_row_last_column,
    ];
    let all = s
        .index
        .query(&s.arena, everything(9000, 16_000, 40_000, -1))
        .unwrap();
    assert_eq!(all, expected);
    s.index.release(Some(&all));
    let centred = s
        .index
        .centre_query(&s.arena, 9000, 16_000, 40_000, |_| true)
        .unwrap();
    assert_eq!(centred, expected);
    s.index.release(Some(&centred));

    assert_eq!(
        s.index.box_query(&s.arena, 0, 0, 1500, 1500, |_| true),
        [first_row_first_column]
    );
    let column = s
        .index
        .query(&s.arena, everything(512, 20_000, 14_900, -1))
        .unwrap();
    assert_eq!(
        column[..2],
        [middle_row_first_column, last_row_first_column]
    );
    s.index.release(Some(&column));

    s.index.rebuild(&s.arena, &[middle]);
    let after = s
        .index
        .query(&s.arena, everything(9000, 16_000, 40_000, -1))
        .unwrap();
    assert_eq!(after, [middle]);
    s.index.release(Some(&after));
}

#[test]
fn more_than_sixty_four_entities_are_each_answered_once() {
    let mut s = set_up();
    let many: Vec<EntityRef> = (0..70)
        .map(|id| on_bucket_corner(&mut s.arena, id))
        .collect();
    s.index.rebuild(&s.arena, &many);
    let (i, a) = (&s.index, &s.arena);
    let x = 5 * BUCKET_UNITS;

    let found = i.query(a, everything(x, x, 2000, -1)).unwrap();
    assert_eq!(found, many);
    i.release(Some(&found));
    let centred = i.centre_query(a, x, x, 2000, |_| true).unwrap();
    assert_eq!(centred, many);
    i.release(Some(&centred));
    assert_eq!(i.box_query(a, x, x, 2000, 2000, |_| true), many);
    let segment = i
        .segment_query(x - 600, x, x + 600, x, 600, |_| true)
        .unwrap();
    assert_eq!(segment, many);
    i.release(Some(&segment));
    let listed = i.list_query(a, false).unwrap();
    assert_eq!(listed, many);
    i.release(Some(&listed));
    let one_side = i.query(a, everything(x, x, 2000, 0)).unwrap();
    let side_one: Vec<EntityRef> = many
        .iter()
        .copied()
        .filter(|&e| a.grid(e).side == 1)
        .collect();
    assert_eq!(one_side, side_one);
    i.release(Some(&one_side));
}

#[test]
fn an_entity_put_in_twice_is_answered_once() {
    let mut s = set_up();
    s.index.clear();
    s.index.insert(&s.arena, s.unit);
    s.index.insert(&s.arena, s.princess_top_left);
    s.index.insert(&s.arena, s.unit);
    let (i, a) = (&s.index, &s.arena);
    let expected = [s.princess_top_left, s.unit];

    let found = i
        .query(a, SpatialQuery::target_candidates(3500, 10_000, 8000))
        .unwrap();
    assert_eq!(found, expected);
    i.release(Some(&found));
    let centred = i.centre_query(a, 3500, 10_000, 8000, |_| true).unwrap();
    assert_eq!(centred, expected);
    i.release(Some(&centred));
    assert_eq!(i.box_query(a, 3500, 10_000, 4000, 4000, |_| true), expected);
    let segment = i
        .segment_query(3500, 6500, 3500, 10_000, 2000, |_| true)
        .unwrap();
    assert_eq!(segment, expected);
    i.release(Some(&segment));
    let listed = i.list_query(a, false).unwrap();
    assert_eq!(listed, expected);
    i.release(Some(&listed));
}

#[test]
fn the_centre_query_retests_a_rejected_entity_and_allows_a_query_within_its_filter() {
    let mut arena = GridArena::default();
    let corner = on_bucket_corner(&mut arena, 1);
    let other = on_bucket_corner(&mut arena, 2);
    let mut index = SpatialIndex::new(36, 64);
    index.rebuild(&arena, &[corner, other]);
    let x = 5 * BUCKET_UNITS;

    let mut tested = Vec::new();
    let found = index
        .centre_query(&arena, x, x, 2000, |entity| {
            tested.push(name(&arena, entity));
            let inner = index.query(&arena, everything(x, x, 2000, -1)).unwrap();
            assert_eq!(inner, [corner, other]);
            index.release(Some(&inner));
            entity == corner
        })
        .unwrap();

    assert_eq!(found, [corner]);
    assert_eq!(
        tested,
        ["corner_1", "corner_2", "corner_2", "corner_2", "corner_2"]
    );
}

#[test]
fn more_than_sixty_four_bucket_rows_are_refused() {
    let message = std::panic::catch_unwind(|| SpatialIndex::new(ARENA_CELLS_WIDE, 140))
        .err()
        .and_then(|p| p.downcast_ref::<String>().cloned())
        .expect("refused");
    assert!(message.contains("69 bucket rows"), "{message}");
}
