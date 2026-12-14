//! The reference setter: what storing a reference does to the attack timing.

mod pathfinding_target_fixture;

use crsim_core::pathfinding::grid_entities::EntityRef;
use crsim_core::pathfinding::grid_entity_state::MOVING;
use crsim_core::pathfinding::target::reference_setter::set_reference;
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_outcome::TargetingOutcome;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use pathfinding_target_fixture::{Validate, World};

struct Fixture {
    w: World,
    unit: TargetingState,
    tower: EntityRef,
    outcome: TargetingOutcome,
}

fn set_up() -> Fixture {
    let mut w = World {
        validate: Validate::Always(true),
        ..World::default()
    };
    let mut owner = World::entity("", 0, 0, 3500, 24_000, 500);
    owner.state = MOVING;
    let owner = w.add(owner, None);
    let unit = TargetingState::new(
        owner,
        TargetingConfig {
            has_on_starting_attack_action: true,
            ..TargetingConfig::for_unit(1200, 5500, 500, 1200, 700, true, false)
        },
    );
    let mut tower_entity = World::entity("", 0, 1, 3500, 25_500, 1000);
    tower_entity.building = true;
    let tower = w.add(
        tower_entity,
        Some(TargetingConfig::tower(
            "PrincessTower",
            7500,
            7500,
            1000,
            800,
            0,
            true,
        )),
    );
    Fixture {
        w,
        unit,
        tower,
        outcome: TargetingOutcome::default(),
    }
}

impl Fixture {
    fn store(&mut self, reference: EntityRef) {
        set_reference(
            &mut self.unit,
            Some(reference),
            false,
            true,
            false,
            &mut self.w,
            &mut self.outcome,
        );
    }
}

#[test]
fn the_action_runs_again_for_a_target_already_in_range() {
    let mut f = set_up();
    f.unit.attack_timer_ms = 400;
    f.store(f.tower);
    assert_eq!(f.w.action_runs, 1);
    assert_eq!(f.unit.attack_timer_ms, 400, "the timing is left alone");
}

#[test]
fn no_action_before_the_attack_has_started() {
    let mut f = set_up();
    f.unit.attack_timer_ms = 0;
    f.store(f.tower);
    assert_eq!(f.w.action_runs, 0);
}

#[test]
fn no_action_without_an_action_column() {
    let mut f = set_up();
    f.unit.config.has_on_starting_attack_action = false;
    f.unit.attack_timer_ms = 400;
    f.store(f.tower);
    assert_eq!(f.w.action_runs, 0);
}

#[test]
fn the_wind_up_column_clears_the_attack_instead() {
    let mut f = set_up();
    f.unit.config.load_after_retarget = true;
    f.unit.attack_timer_ms = 400;
    f.store(f.tower);
    assert_eq!(f.w.action_runs, 0);
    assert_eq!(f.unit.attack_timer_ms, 0);
}
