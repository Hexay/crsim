//! Pathfinding/move: displacement (one step toward a point, and the charge
//! bookkeeping it tails into).

#[path = "pathfinding_move_stub/mod.rs"]
mod stub;
#[path = "pathfinding_move_support/mod.rs"]
mod support;

use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::grid_entity_state as states;
use crsim_core::pathfinding::math::fixed_math;
use crsim_core::pathfinding::r#move::displacement;
use crsim_core::pathfinding::r#move::movement_chain::MovementChain;
use crsim_core::pathfinding::r#move::movement_config::MovementConfig;
use crsim_core::pathfinding::r#move::movement_globals::MovementGlobals;
use crsim_core::pathfinding::r#move::movement_state::MovementState;
use stub::StubMovementQueries;
use support::{bits, no_tables, standard_grid};

struct F {
    arena: GridArena,
    owner: EntityRef,
    component: MovementState,
    queries: StubMovementQueries,
}

fn setup() -> F {
    let mut component = MovementState::for_side(0, 3500, 10000);
    component.route_dir_x = 81;
    component.route_dir_y = 243;
    let mut arena = GridArena::default();
    let owner = arena.push(GridEntity {
        flag_bits: bits(),
        x: 3500,
        y: 10000,
        dir_x: 0,
        dir_y: 256,
        state: states::MOVING,
        ..GridEntity::default()
    });
    F {
        arena,
        owner,
        component,
        queries: StubMovementQueries::default(),
    }
}

impl F {
    fn displace(&mut self, tx: i32, ty: i32, budget: i32, update_facing: i32) -> i32 {
        let grid = standard_grid();
        let config = MovementConfig::for_ground_unit();
        let globals = MovementGlobals::for_standard_arena(36);
        let mut chain = MovementChain::with_others(&grid, &config, &globals, None, Vec::new());
        displacement::displace(
            &mut self.component,
            &mut self.arena,
            self.owner,
            &grid,
            &config,
            &globals,
            &mut self.queries,
            &mut chain,
            tx,
            ty,
            budget,
            update_facing,
            0,
        )
    }

    fn o(&self) -> &GridEntity {
        &self.arena.entities[self.owner.index()]
    }

    fn at(&self) -> (i32, i32) {
        (self.o().x, self.o().y)
    }
}

#[test]
fn a_step_toward_the_next_waypoint_moves_turns_and_reports_arrival() {
    if no_tables() {
        return;
    }
    let mut f = setup();
    assert_eq!(f.displace(3250, 10250, 60, 1), 60);
    assert_eq!(f.at(), (3458, 10042));
    assert_eq!((f.o().dir_x, f.o().dir_y), (-181, 181));
    assert_eq!(f.component.waypoint_reached, 1);
}

#[test]
fn a_shut_facing_gate_leaves_the_facing_alone() {
    if no_tables() {
        return;
    }
    let mut f = setup();
    f.displace(3250, 10250, 60, 0);
    assert_eq!(f.at(), (3458, 10042));
    assert_eq!((f.o().dir_x, f.o().dir_y), (0, 256));
}

#[test]
fn a_step_is_capped_at_two_hundred_and_fifty_units() {
    if no_tables() {
        return;
    }
    let mut f = setup();
    assert_eq!(f.displace(13500, 10000, 400, 1), 250);
    assert_eq!(f.at(), (3750, 10000));
    assert_eq!(f.component.waypoint_reached, 0);
}

#[test]
fn a_target_on_the_unit_itself_steps_one_unit_and_keeps_the_facing() {
    if no_tables() {
        return;
    }
    let mut f = setup();
    assert_eq!(f.displace(3500, 10000, 60, 1), 1);
    assert_eq!(f.at(), (3500, 10000));
    assert_eq!(f.o().dir_y, 256);
    assert_eq!(f.component.waypoint_reached, 1);
}

fn along_width(target_offset: i32) -> F {
    let mut f = setup();
    f.component.route_dir_x = 256;
    f.component.route_dir_y = 0;
    assert_eq!(f.displace(3500 + target_offset, 10_000, 60, 0), 60);
    assert_eq!(f.at(), (3560, 10_000));
    f
}

#[test]
fn a_projected_remaining_distance_of_exactly_a_thousand_counts_as_arrival() {
    if no_tables() {
        return;
    }
    assert_eq!(along_width(1060).component.waypoint_reached, 1);
}

#[test]
fn a_projected_remaining_distance_of_one_more_than_a_thousand_does_not() {
    if no_tables() {
        return;
    }
    assert_eq!(along_width(1061).component.waypoint_reached, 0);
}

#[test]
fn an_avoidance_blend_rotates_the_step_sideways() {
    if no_tables() {
        return;
    }
    let mut f = setup();
    f.component.avoidance_blend = 100;
    f.displace(3250, 10250, 60, 1);
    assert_eq!(f.at(), (3486, 10058));
    assert_eq!(f.component.work_vector, [-14, 58]);
}

#[test]
fn a_blend_beyond_the_clamp_still_rotates_within_it() {
    if no_tables() {
        return;
    }
    let mut f = setup();
    f.component.avoidance_blend = -200;
    f.displace(3250, 10250, 60, 1);
    assert_eq!(f.at(), (3448, 9971));
}

#[test]
fn an_accumulated_push_is_averaged_added_and_then_cleared() {
    if no_tables() {
        return;
    }
    let mut f = setup();
    f.component.push_x = -600;
    f.component.push_y = 200;
    f.component.push_count = 2;
    f.displace(3250, 10250, 60, 1);
    assert_eq!(f.at(), (3316, 10089));
    assert_eq!(
        (f.component.push_x, f.component.push_y, f.component.push_count),
        (0, 0, 0)
    );
}

#[test]
fn a_long_push_is_clamped_to_a_fixed_length_before_it_is_added() {
    if no_tables() {
        return;
    }
    let mut f = setup();
    f.component.push_x = -1200;
    f.component.push_y = 400;
    f.component.push_count = 2;
    f.displace(3250, 10250, 60, 1);
    assert_eq!(f.at(), (3316, 10089));
}

#[test]
fn an_active_charge_grows_with_every_step_taken() {
    if no_tables() {
        return;
    }
    let mut f = setup();
    f.component.charge_progress = 0;
    f.queries.has_modifier_component = true;
    f.queries.charge_range_from_modifiers = 2000;
    f.displace(3250, 10250, 60, 1);
    assert_eq!(f.component.charge_progress, 30);
}

#[test]
fn a_completed_charge_sets_the_charging_flag() {
    if no_tables() {
        return;
    }
    let mut f = setup();
    f.component.charge_progress = 9990;
    f.queries.has_modifier_component = true;
    f.queries.charge_range_from_modifiers = 100;
    f.displace(3250, 10250, 60, 1);
    assert_eq!(f.component.charge_progress, 10590);
    assert_eq!(f.o().pending_flags, bits().charging());
}

#[test]
fn the_guarded_helpers_agree_with_the_documented_lengths() {
    assert_eq!(fixed_math::guarded_distance(300, 400), 500);
    let mut vector = [300, 400];
    assert_eq!(fixed_math::normalize(&mut vector, 256), 500);
    assert_eq!(vector, [153, 204]);
}
