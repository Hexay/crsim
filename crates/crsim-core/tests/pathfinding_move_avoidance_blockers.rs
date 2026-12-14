//! Pathfinding/move: the avoidance handler, blockers and several neighbours at once.

#[path = "pathfinding_move_stub/mod.rs"]
mod stub;
#[path = "pathfinding_move_support/mod.rs"]
mod support;

use crsim_core::pathfinding::grid::route::Route;
use crsim_core::pathfinding::grid_entity_state as states;
use support::{Avoid, NEXT_NODE, no_tables};

fn walking_next() -> Avoid {
    let mut f = Avoid::new();
    f.component.route = Route::of(&[NEXT_NODE]);
    f
}

#[test]
fn a_head_on_mover_blocks() {
    if no_tables() {
        return;
    }
    let mut f = walking_next();
    let m = f.mover(2, 3400, 10400, (0, -256), states::MOVING);
    f.run(&[m]);
    assert_eq!(f.blend(), 200);
}

#[test]
fn a_blocker_lends_its_own_blend() {
    if no_tables() {
        return;
    }
    let mut f = walking_next();
    let other = f.mover(2, 3400, 10400, (0, -256), states::MOVING);
    f.queries.neighbour_blend.insert(other, -30);
    f.run(&[other]);
    // Its position alone would have given +200; its own blend overrides that.
    assert_eq!(f.blend(), -200);
}

#[test]
fn a_blocker_on_the_right_steers_the_other_way() {
    if no_tables() {
        return;
    }
    let mut f = walking_next();
    let m = f.mover(2, 3600, 10400, (0, -256), states::MOVING);
    f.run(&[m]);
    assert_eq!(f.blend(), -200);
}

#[test]
fn a_mover_heading_the_same_way_is_ignored() {
    if no_tables() {
        return;
    }
    let mut f = walking_next();
    let m = f.mover(2, 3500, 10400, (0, 256), states::MOVING);
    f.run(&[m]);
    assert_eq!(f.blend(), 0);
}

#[test]
fn an_attacking_mover_blocks_even_facing_away() {
    if no_tables() {
        return;
    }
    let mut f = walking_next();
    let m = f.mover(2, 3400, 10400, (0, 256), states::ATTACKING);
    f.run(&[m]);
    assert_eq!(f.blend(), 200);
}

#[test]
fn a_mover_with_a_special_load_blocks() {
    if no_tables() {
        return;
    }
    let mut f = walking_next();
    let other = f.mover(2, 3400, 10400, (0, 256), states::MOVING);
    f.queries.neighbour_special_load.insert(other, 1);
    f.run(&[other]);
    assert_eq!(f.blend(), 200);
}

#[test]
fn a_mover_without_the_state_override_keeps_its_facing() {
    if no_tables() {
        return;
    }
    let mut f = walking_next();
    let other = f.mover(2, 3400, 10400, (0, 256), states::ATTACKING);
    f.entity(other).targetable = 0;
    f.run(&[other]);
    assert_eq!(f.blend(), 0);
}

#[test]
fn a_charging_unit_only_gives_way_to_something_heavier() {
    if no_tables() {
        return;
    }
    let mut f = walking_next();
    f.component.charge_progress = 12000;
    let owner = f.owner;
    f.entity(owner).mass = 8;
    let m = f.mover(2, 3400, 10400, (0, -256), states::MOVING);
    f.run(&[m]);
    assert_eq!(f.blend(), 0);

    let mut f = walking_next();
    f.component.charge_progress = 12000;
    let owner = f.owner;
    f.entity(owner).mass = 3;
    let heavy = f.mover(2, 3400, 10400, (0, -256), states::MOVING);
    f.entity(heavy).mass = 8;
    f.run(&[heavy]);
    assert_eq!(f.blend(), 200);
}

#[test]
fn blockers_alone_leave_an_existing_blend_alone() {
    if no_tables() {
        return;
    }
    let mut f = walking_next();
    f.component.avoidance_blend = 100;
    let m = f.mover(2, 3400, 10400, (0, -256), states::MOVING);
    f.run(&[m]);
    assert_eq!(f.blend(), 100);
}

#[test]
fn the_last_obstacle_decides() {
    if no_tables() {
        return;
    }
    let mut f = walking_next();
    let a = f.obstacle(2, 3000, 10200);
    let b = f.obstacle(3, 4000, 10200);
    f.run(&[a, b]);
    assert_eq!(f.blend(), -200);
}

#[test]
fn an_obstacle_outranks_a_blocker() {
    if no_tables() {
        return;
    }
    let mut f = walking_next();
    let obstacle = f.obstacle(2, 3000, 10200);
    let blocker = f.mover(3, 3400, 10400, (0, -256), states::MOVING);
    f.queries.neighbour_blend.insert(blocker, 15);
    f.run(&[obstacle, blocker]);
    // The blocker's own blend would also have given +200; the obstacle's side is what is used.
    assert_eq!(f.blend(), 200);
}

fn two_blockers(start: i32) -> i32 {
    let mut f = walking_next();
    f.component.avoidance_blend = start;
    let a = f.mover(2, 3000, 10200, (0, -256), states::MOVING);
    let b = f.mover(3, 4000, 10200, (0, -256), states::MOVING);
    f.run(&[a, b]);
    f.blend()
}

#[test]
fn with_blockers_only_the_last_hint_decides() {
    if no_tables() {
        return;
    }
    assert_eq!(two_blockers(0), -200);
    assert_eq!(two_blockers(40), 40);
}
