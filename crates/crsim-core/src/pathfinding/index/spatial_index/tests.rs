//! `query_into` from the spans (first_met.rs) against the bucket walk it stands for, over random indexes and
//! queries; the walk is forced by marking the cells reinserted.

use std::sync::Arc;

use super::SpatialIndex;
use crate::pathfinding::grid_entities::{EntityRef, GridArena};
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::index::spatial_query::SpatialQuery;

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as i32
    }

    fn between(&mut self, low: i32, high: i32) -> i32 {
        low + self.below(high - low + 1)
    }
}

fn answer(index: &SpatialIndex, arena: &GridArena, query: SpatialQuery) -> Option<Vec<EntityRef>> {
    let found = index.query(arena, query);
    index.release(found.as_deref());
    found
}

#[test]
fn spans_answer_as_the_bucket_walk() {
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    let mut nonempty = 0;
    for case in 0..20_000 {
        let (cells_wide, cells_high) = (rng.between(1, 40), rng.between(1, 130));
        let (map_x, map_y) = (cells_wide * 500, cells_high * 500);
        let mut arena = GridArena::default();
        let count = if rng.below(8) == 0 { rng.between(60, 90) } else { rng.between(0, 30) };
        let mut order: Vec<EntityRef> = (0..count)
            .map(|id| {
                arena.push(GridEntity {
                    id,
                    x: rng.between(-1500, map_x + 1500),
                    y: rng.between(-1500, map_y + 1500),
                    collision_radius: rng.between(0, 1500),
                    entity_type: rng.between(0, 7),
                    side: [0, 1, 100][rng.below(3) as usize],
                    building: rng.below(4) == 0,
                    crown_tower: rng.below(6) == 0,
                    movement_active: rng.below(2) == 0,
                    ..GridEntity::default()
                })
            })
            .collect();
        if count > 0 && rng.below(10) == 0 {
            order.push(order[rng.below(count) as usize]);
        }
        let mut index = SpatialIndex::new(cells_wide, cells_high);
        index.rebuild(&arena, &order);
        let mut walk = index.clone();
        Arc::make_mut(&mut walk.cells).reinserted = true;
        for _ in 0..8 {
            let query = SpatialQuery::new(
                rng.between(-3000, map_x + 3000),
                rng.between(-3000, map_y + 3000),
                rng.between(-200, 12_000),
                if rng.below(3) == 0 { rng.between(1, 6000) } else { 0 },
                rng.below(2) == 0,
                rng.below(2) == 0,
                if rng.below(2) == 0 { 0 } else { rng.between(1, 255) },
                [-1, 0, 1, 2][rng.below(4) as usize],
            );
            let expected = answer(&walk, &arena, query);
            assert_eq!(answer(&index, &arena, query), expected, "case {case} query {query:?}");
            nonempty += i32::from(expected.is_some_and(|found| !found.is_empty()));
        }
    }
    assert!(nonempty > 50_000, "too few non-empty answers: {nonempty}");
}
