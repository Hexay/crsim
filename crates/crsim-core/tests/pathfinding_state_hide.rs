//! The hide counter of a Tesla, 800 ms down and 800 up, visit by visit.

use crsim_core::pathfinding::grid_entity_state::{ATTACKING, DEPLOYING, STANDING};
use crsim_core::pathfinding::state::hide_handler::{self, APPEAR_EFFECT, HIDE_EFFECT};

const HIDE: i32 = 800;
const UP: i32 = 800;
const STEP: i32 = 50;

fn visit(counter: i32, state: i32, step: i32, effects: &mut Vec<String>) -> i32 {
    hide_handler::visit(counter, state, step, true, HIDE, UP, true, effects)
}

#[test]
fn idle_it_goes_down_and_stays() {
    let mut effects = Vec::new();
    let mut counter = visit(0, STANDING, STEP, &mut effects);
    assert_eq!(counter, 50);
    assert_eq!(effects, [HIDE_EFFECT]);
    for _ in 0..15 {
        assert!(!hide_handler::hidden(counter, HIDE));
        counter = visit(counter, STANDING, STEP, &mut effects);
    }
    assert_eq!(counter, HIDE);
    assert!(hide_handler::hidden(counter, HIDE));
    assert_eq!(visit(counter, STANDING, STEP, &mut effects), HIDE);
    assert_eq!(effects, [HIDE_EFFECT]);
}

#[test]
fn attacking_it_rises_and_comes_up() {
    let mut effects = Vec::new();
    let mut counter = visit(HIDE, ATTACKING, STEP, &mut effects);
    assert_eq!(counter, 850);
    assert_eq!(effects, [APPEAR_EFFECT]);
    for _ in 0..14 {
        counter = visit(counter, ATTACKING, STEP, &mut effects);
    }
    assert_eq!(counter, 1550);
    assert_eq!(visit(counter, ATTACKING, STEP, &mut effects), 0);
    assert_eq!(visit(0, ATTACKING, STEP, &mut effects), 0);
    assert_eq!(effects, [APPEAR_EFFECT]);
}

#[test]
fn attacking_part_way_down_it_turns_back() {
    let mut past = Vec::new();
    assert_eq!(visit(400, ATTACKING, STEP, &mut past), -450);
    assert_eq!(past, [APPEAR_EFFECT]);
    let mut before: Vec<String> = Vec::new();
    assert_eq!(visit(300, ATTACKING, STEP, &mut before), -350);
    assert!(before.is_empty());
    let mut counter = -550;
    for _ in 0..10 {
        counter = visit(counter, ATTACKING, STEP, &mut before);
        assert!(!hide_handler::hidden(counter, HIDE));
    }
    assert_eq!(counter, -50);
    assert_eq!(visit(counter, ATTACKING, STEP, &mut before), 0);
    assert!(before.is_empty());
}

#[test]
fn a_step_of_zero_holds_the_counter() {
    let mut effects: Vec<String> = Vec::new();
    assert_eq!(visit(400, STANDING, 0, &mut effects), 400);
    assert_eq!(visit(HIDE, ATTACKING, 0, &mut effects), HIDE);
    assert!(effects.is_empty());
}

#[test]
fn deploying_buildings_and_rows_that_do_not_hide() {
    let mut effects: Vec<String> = Vec::new();
    assert_eq!(visit(0, DEPLOYING, STEP, &mut effects), 0);
    assert_eq!(
        hide_handler::visit(0, STANDING, STEP, true, HIDE, UP, false, &mut effects),
        50
    );
    assert_eq!(
        hide_handler::visit(HIDE, ATTACKING, STEP, true, HIDE, UP, false, &mut effects),
        850
    );
    assert!(effects.is_empty());
    assert_eq!(
        hide_handler::visit(0, STANDING, STEP, false, HIDE, UP, true, &mut effects),
        0
    );
    assert!(effects.is_empty());
}

#[test]
fn coming_back_up_past_zero_counts_a_whole_period_on() {
    let mut effects: Vec<String> = Vec::new();
    assert_eq!(visit(-50, STANDING, STEP, &mut effects), HIDE);
    assert_eq!(visit(-50, ATTACKING, STEP, &mut effects), 0);
    assert_eq!(visit(-30, ATTACKING, STEP, &mut effects), 0);
    assert!(effects.is_empty());
}

#[test]
fn hidden_only_at_the_hide_time() {
    assert!(hide_handler::hidden(HIDE, HIDE));
    assert!(!hide_handler::hidden(HIDE - STEP, HIDE));
    assert!(!hide_handler::hidden(HIDE + STEP, HIDE));
    assert!(!hide_handler::hidden(HIDE + UP - STEP, HIDE));
    assert!(!hide_handler::hidden(0, HIDE));
}
