//! The default target selection: the tower a unit walks at by default.

mod pathfinding_target_fixture;

use crsim_core::pathfinding::grid_entities::EntityRef;
use crsim_core::pathfinding::target::default_selection_queries::DefaultSelectionQueries;
use crsim_core::pathfinding::target::default_target_selection::{
    Rules, approx_distance, rank_candidates, select_default_target,
};
use crsim_core::pathfinding::target::target_predicate::TargetPredicate;
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use pathfinding_target_fixture::World;

const ARENA_HEIGHT_CELLS: i32 = 64;
/// Well past the first ten walking visits, so the lane rule is over.
const LONG_ELAPSED_MS: i32 = 1700;

struct Fixture {
    w: World,
    king: EntityRef,
    left: EntityRef,
    right: EntityRef,
}

fn tower(w: &mut World, name: &str, id: i32, x: i32, y: i32, lane: i32, king: bool) -> EntityRef {
    let mut e = World::entity(name, id, 1, x, y, if king { 1400 } else { 1000 });
    e.lane = lane;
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
    let king = tower(&mut w, "KingTower_1_0", 4, 9000, 29000, 2, true);
    let left = tower(&mut w, "PrincessTower_1_1", 5, 3500, 25500, 1, false);
    let right = tower(&mut w, "PrincessTower_1_2", 6, 14500, 25500, 2, false);
    Fixture {
        w,
        king,
        left,
        right,
    }
}

impl Fixture {
    fn candidates(&self) -> Vec<EntityRef> {
        vec![self.king, self.left, self.right]
    }

    fn select_with(
        &self,
        unit: (i32, i32, i32),
        elapsed_ms: i32,
        list: &[EntityRef],
        validate: &mut impl TargetPredicate,
    ) -> Option<EntityRef> {
        select_default_target(
            unit.0,
            unit.1,
            unit.2,
            elapsed_ms,
            ARENA_HEIGHT_CELLS,
            Some(self.king),
            list,
            &Rules::standard(),
            &DefaultSelectionQueries::standard_1v1(),
            &self.w,
            validate,
        )
    }

    fn select(&self, x: i32, y: i32, lane: i32, list: &[EntityRef]) -> Option<EntityRef> {
        self.select_with((x, y, lane), LONG_ELAPSED_MS, list, &mut |_: EntityRef| {
            true
        })
    }

    fn select_after(&self, elapsed_ms: i32) -> Option<EntityRef> {
        self.select_with(
            (9000, 12000, 1),
            elapsed_ms,
            &self.candidates(),
            &mut |_: EntityRef| true,
        )
    }
}

#[test]
fn left_deployment_takes_the_left_tower() {
    let f = set_up();
    assert_eq!(f.select(3500, 10000, 1, &f.candidates()), Some(f.left));
}

#[test]
fn right_deployment_takes_the_right_tower() {
    let f = set_up();
    assert_eq!(f.select(14500, 10000, 2, &f.candidates()), Some(f.right));
}

#[test]
fn centre_deployment_takes_the_king_tower() {
    let f = set_up();
    assert_eq!(f.select(9000, 12000, 2, &f.candidates()), Some(f.king));
}

#[test]
fn without_the_king_the_centre_takes_a_princess_tower() {
    let f = set_up();
    assert_eq!(f.select(9000, 12000, 2, &[f.left, f.right]), Some(f.left));
}

#[test]
fn past_the_middle_the_right_tower_wins() {
    let f = set_up();
    assert_eq!(f.select(12000, 20000, 2, &f.candidates()), Some(f.right));
}

#[test]
fn a_refused_candidate_keeps_the_seed() {
    let f = set_up();
    let chosen = f.select_with(
        (3500, 10000, 1),
        LONG_ELAPSED_MS,
        &f.candidates(),
        &mut |_: EntityRef| false,
    );
    assert_eq!(chosen, Some(f.king));
}

#[test]
fn a_fresh_unit_stays_in_its_lane() {
    let f = set_up();
    // From the middle the king tower is the closest in x, but it is in lane 2.
    assert_eq!(f.select_after(450), Some(f.left));
    assert_eq!(f.select_after(0), Some(f.left));
    assert_eq!(f.select_after(500), Some(f.king));
}

#[test]
fn refused_candidates_still_lower_the_threshold() {
    let f = set_up();
    let left = f.left;
    let ranking = rank_candidates(
        3500,
        10000,
        1,
        ARENA_HEIGHT_CELLS,
        &f.candidates(),
        Some(f.king),
        i32::MAX,
        false,
        false,
        &f.w,
        &mut |c: EntityRef| c != left,
    );
    // The left tower scores best and is refused; the right scores worse than what it left behind.
    assert_eq!(ranking.selected, Some(f.king));
    assert_eq!(ranking.threshold, 15500 * 15500);
}

#[test]
fn approximate_distance() {
    assert_eq!(approx_distance(3, 4), 5);
    assert_eq!(approx_distance(1000, 0), 1000);
    assert_eq!(approx_distance(600, 800), 1048);
}
