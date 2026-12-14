//! Pathfinding/move: the push pass (pushes summed from overlapping neighbours).

#[path = "pathfinding_move_stub/mod.rs"]
mod stub;
#[path = "pathfinding_move_support/mod.rs"]
mod support;

use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::r#move::movement_chain::MovementChain;
use crsim_core::pathfinding::r#move::movement_config::MovementConfig;
use crsim_core::pathfinding::r#move::movement_globals::MovementGlobals;
use crsim_core::pathfinding::r#move::movement_state::MovementState;
use crsim_core::pathfinding::r#move::push_pass;
use stub::StubMovementQueries;
use support::standard_grid;

fn neighbour(id: i32, x: i32, y: i32, side: i32, mass: i32, radius: i32, moving: bool) -> GridEntity {
    GridEntity {
        id,
        x,
        y,
        side,
        mass,
        collision_radius: radius,
        movement_component: moving,
        movement_active: moving,
        ..GridEntity::default()
    }
}

struct F {
    arena: GridArena,
    owner: EntityRef,
    component: MovementState,
    queries: StubMovementQueries,
}

fn setup() -> F {
    let mut arena = GridArena::default();
    let owner = arena.push(neighbour(1, 3500, 10000, 0, 6, 500, true));
    F {
        arena,
        owner,
        component: MovementState::for_side(0, 3500, 10000),
        queries: StubMovementQueries::default(),
    }
}

impl F {
    fn run(&mut self, others: Vec<GridEntity>) {
        let refs: Vec<EntityRef> = others.into_iter().map(|e| self.arena.push(e)).collect();
        let grid = standard_grid();
        let config = MovementConfig::for_ground_unit();
        let globals = MovementGlobals::for_standard_arena(36);
        let mut chain = MovementChain::with_others(&grid, &config, &globals, None, refs.clone());
        push_pass::push_pass(
            &mut self.component,
            &self.arena,
            self.owner,
            &refs,
            &mut self.queries,
            &mut chain,
        );
    }

    fn owner_mut(&mut self) -> &mut GridEntity {
        &mut self.arena.entities[self.owner.index()]
    }

    fn push(&self) -> (i32, i32, i32) {
        (
            self.component.push_x,
            self.component.push_y,
            self.component.push_count,
        )
    }
}

#[test]
fn a_unit_standing_alone_is_not_pushed_at_all() {
    let mut f = setup();
    f.run(vec![]);
    assert_eq!(f.push(), (0, 0, 0));
}

#[test]
fn an_ally_to_the_right_pushes_the_unit_left() {
    let mut f = setup();
    f.run(vec![neighbour(2, 3700, 10000, 0, 6, 500, true)]);
    assert_eq!(f.push(), (-300, 0, 1));
}

#[test]
fn two_neighbours_each_add_their_own_push() {
    let mut f = setup();
    f.run(vec![
        neighbour(2, 3700, 10000, 0, 6, 500, true),
        neighbour(3, 3400, 10300, 1, 6, 500, true),
    ]);
    assert_eq!(f.push(), (-206, -284, 2));
}

#[test]
fn a_unit_sharing_a_position_with_a_building_is_pushed_back_toward_its_own_side() {
    let mut f = setup();
    f.run(vec![neighbour(4, 3500, 10000, 0, 12, 1000, false)]);
    assert_eq!(f.push(), (0, -300, 1));
}

#[test]
fn the_opposite_side_is_pushed_the_other_way_out_of_a_coincident_position() {
    let mut f = setup();
    f.owner_mut().side = 1;
    f.queries.owner_side = 1;
    f.run(vec![neighbour(4, 3500, 10000, 0, 12, 1000, false)]);
    assert_eq!(f.component.push_y, 300);
}

#[test]
fn a_unit_without_a_collision_radius_is_never_pushed() {
    let mut f = setup();
    f.owner_mut().collision_radius = 0;
    f.run(vec![neighbour(2, 3700, 10000, 0, 6, 500, true)]);
    assert_eq!(f.component.push_count, 0);
}

#[test]
fn a_neighbour_left_in_the_air_by_its_own_height_does_not_push() {
    let mut f = setup();
    // The height its own movement writes, with no height offset: the live height is compared.
    let lifted = GridEntity {
        z: 500,
        ..neighbour(2, 3700, 10000, 0, 6, 500, true)
    };
    f.run(vec![lifted]);
    assert_eq!(f.component.push_count, 0);
    assert_eq!(f.component.push_x, 0);
}

#[test]
fn a_neighbour_out_of_reach_adds_nothing() {
    let mut f = setup();
    f.run(vec![neighbour(2, 5000, 10000, 0, 6, 500, true)]);
    assert_eq!(f.component.push_count, 0);
}

#[test]
fn a_neighbour_with_an_inactive_movement_component_is_not_static() {
    // A unit waiting to deploy keeps its switched-off component, so it reaches with the unit's
    // whole radius of 700, not the clamped 500: 500 + 700 covers the 1100 between them.
    let mut f = setup();
    f.owner_mut().collision_radius = 700;
    let waiting = GridEntity {
        movement_active: false,
        ..neighbour(2, 4600, 10000, 0, 6, 500, true)
    };
    f.run(vec![waiting]);
    assert_eq!(f.component.push_count, 1);
    assert!(f.component.push_x < 0);
}

#[test]
fn two_aligned_static_neighbours_copy_a_single_axis_push_onto_the_other_axis() {
    let mut f = setup();
    f.run(vec![
        neighbour(2, 3500, 10900, 0, 0, 500, false),
        neighbour(3, 3500, 11000, 0, 0, 500, false),
    ]);
    assert_eq!(f.push(), (-2, -2, 2));
}

#[test]
fn one_static_neighbour_leaves_a_single_axis_push_alone() {
    let mut f = setup();
    f.run(vec![neighbour(2, 3500, 10900, 0, 0, 500, false)]);
    assert_eq!(f.component.push_y, -1);
    assert_eq!(f.component.push_x, 0);
}
