//! The attack timer advance: how one attack tick moves the attack time, the load
//! countdown and the burst timer.

mod pathfinding_target_fixture;

use crsim_core::pathfinding::grid_entities::EntityRef;
use crsim_core::pathfinding::target::attack_sequence_entry::AttackSequenceEntry;
use crsim_core::pathfinding::target::attack_timer_advance::advance;
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_outcome::TargetingOutcome;
use crsim_core::pathfinding::target::targeting_queries::TargetingQueries;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use pathfinding_target_fixture::World;
use pathfinding_target_fixture::forward::forward_target_views;

const HIT_SPEED: i32 = 1200;
const LOAD: i32 = 700;

/// The two answers the advance pulls from outside.
struct Queries {
    w: World,
    held: bool,
    scale: fn(i32) -> i32,
}

forward_target_views!(Queries, w);

impl TargetingQueries for Queries {
    fn attack_timers_held(&self) -> bool {
        self.held
    }

    fn scale_time_step(&self, base_ms: i32) -> i32 {
        (self.scale)(base_ms)
    }

    fn run_selection(
        &mut self,
        _t: &mut TargetingState,
        _o: &mut TargetingOutcome,
    ) -> Option<EntityRef> {
        None
    }

    fn validate_reference(&self, _t: &TargetingState, _mode: i32) -> bool {
        true
    }

    fn hit(
        &mut self,
        _t: &mut TargetingState,
        _target: Option<EntityRef>,
        _i: i32,
        _e: i32,
        _l: bool,
    ) -> bool {
        false
    }
}

struct Fixture {
    t: TargetingState,
    tower: EntityRef,
    q: Queries,
}

fn set_up() -> Fixture {
    let mut w = World::default();
    let owner = w.add(World::entity("owner", 0, 0, 0, 0, 0), None);
    let tower = w.add(
        World::entity("tower", 0, 0, 0, 0, 0),
        Some(TargetingConfig::tower(
            "tower", 7500, 7500, 1000, 800, 0, true,
        )),
    );
    let cfg = TargetingConfig::for_unit(1200, 5500, 500, HIT_SPEED, LOAD, true, false);
    Fixture {
        t: TargetingState::new(owner, cfg),
        tower,
        q: Queries {
            w,
            held: false,
            scale: |base| base,
        },
    }
}

impl Fixture {
    fn advance(&mut self) {
        advance(&mut self.t, &self.q);
    }

    fn config(&mut self, f: impl FnOnce(&mut TargetingConfig)) {
        f(&mut self.t.config);
    }
}

#[test]
fn a_full_load_is_credited_at_the_start() {
    let mut f = set_up();
    f.t.reference = Some(f.tower);
    f.advance();
    assert_eq!(f.t.attack_timer_ms, LOAD + 50);
    assert_eq!(f.t.load_timer_ms, LOAD, "the countdown is reloaded");
    assert!(
        f.t.hit_in_progress_without_reference,
        "the loaded time is at least the load, and a reference is held"
    );
}

#[test]
fn a_partly_recharged_load_is_credited_in_part() {
    let mut f = set_up();
    f.t.reference = Some(f.tower);
    f.t.load_timer_ms = 500;
    f.advance();
    assert_eq!(f.t.attack_timer_ms, 200 + 50);
    assert_eq!(f.t.load_timer_ms, LOAD);
    assert!(!f.t.hit_in_progress_without_reference);
}

#[test]
fn a_full_credit_without_a_reference_leaves_the_flag() {
    let mut f = set_up();
    f.advance();
    assert_eq!(f.t.attack_timer_ms, LOAD + 50);
    assert!(!f.t.hit_in_progress_without_reference);
}

#[test]
fn a_running_attack_only_steps() {
    let mut f = set_up();
    f.t.attack_timer_ms = 750;
    f.t.load_timer_ms = 650;
    f.advance();
    assert_eq!(f.t.attack_timer_ms, 800);
    assert_eq!(f.t.load_timer_ms, 650);
}

#[test]
fn a_long_load_with_a_short_countdown_is_cleared() {
    let mut f = set_up();
    f.config(|c| c.load_time = 1500);
    f.t.reference = Some(f.tower);
    f.t.load_timer_ms = 1000;
    f.advance();
    assert_eq!(f.t.attack_timer_ms, 50);
    assert_eq!(f.t.load_timer_ms, 0);
    assert!(f.t.hit_in_progress_without_reference);
}

#[test]
fn a_long_load_with_a_long_countdown_ends_the_advance() {
    let mut f = set_up();
    f.config(|c| c.load_time = 1500);
    f.t.reference = Some(f.tower);
    f.t.load_timer_ms = 1300;
    f.t.hit_in_progress_without_reference = true;
    f.advance();
    assert_eq!(f.t.attack_timer_ms, 0);
    assert_eq!(f.t.load_timer_ms, 1300);
    assert!(!f.t.hit_in_progress_without_reference);
}

#[test]
fn a_held_battle_clears_the_attack_time() {
    let mut f = set_up();
    f.q.held = true;
    f.t.attack_timer_ms = 600;
    f.t.load_timer_ms = 300;
    f.t.hit_in_progress_without_reference = true;
    f.t.attack_time_rounded_up = true;
    f.advance();
    assert_eq!(f.t.attack_timer_ms, 0);
    assert_eq!(f.t.load_timer_ms, 300);
    assert!(!f.t.hit_in_progress_without_reference);
    assert!(!f.t.attack_time_rounded_up);
}

#[test]
fn a_step_under_one_moves_nothing() {
    let mut f = set_up();
    f.q.scale = |_| 0;
    f.t.attack_timer_ms = 600;
    f.t.hit_in_progress_without_reference = true;
    f.advance();
    assert_eq!(f.t.attack_timer_ms, 600);
    assert!(!f.t.hit_in_progress_without_reference);
}

#[test]
fn the_step_follows_the_sequence_steps_multiplier() {
    let mut f = set_up();
    f.config(|c| {
        c.attack_sequence_length = 2;
        c.attack_sequence_step_ids = Some(vec![0, 1].into());
        c.attack_sequence_entries = Some(vec![
            AttackSequenceEntry::new(-1, -1, -1, 200),
            AttackSequenceEntry::new(-1, -1, -1, -3),
        ].into());
    });
    f.t.attack_timer_ms = 600;
    f.t.attack_sequence_index = 0;
    f.advance();
    assert_eq!(f.t.attack_timer_ms, 700, "multiplier 200 steps 100");
    f.t.attack_sequence_index = 1;
    f.advance();
    assert_eq!(
        f.t.attack_timer_ms, 700,
        "multiplier -3 halves to -1, under one"
    );
    f.t.attack_sequence_index = TargetingState::NO_SEQUENCE_STEP;
    f.advance();
    assert_eq!(f.t.attack_timer_ms, 750, "no active step: the plain tick");
}

#[test]
fn the_instant_hit_rounds_up_once() {
    let mut f = set_up();
    f.t.instant_hit = true;
    f.t.attack_timer_ms = 750;
    f.advance();
    assert_eq!(f.t.attack_timer_ms, HIT_SPEED);
    assert!(!f.t.charge_strike);
    assert!(!f.t.instant_hit);
    assert!(f.t.attack_time_rounded_up);
    f.advance();
    assert_eq!(
        f.t.attack_timer_ms,
        HIT_SPEED + 50,
        "the next advance steps as usual"
    );
    assert!(!f.t.attack_time_rounded_up);
}

#[test]
fn the_charge_strike_skips_the_load() {
    let mut f = set_up();
    f.t.charge_strike = true;
    f.advance();
    assert_eq!(f.t.attack_timer_ms, HIT_SPEED);
    assert_eq!(f.t.load_timer_ms, 0, "no load happened");
}

#[test]
fn a_running_burst_takes_the_step() {
    let mut f = set_up();
    f.t.attack_timer_ms = 600;
    f.t.burst_progress_ms = 50;
    f.advance();
    assert_eq!(f.t.burst_progress_ms, 100);
    assert_eq!(f.t.attack_timer_ms, 650);
    f.config(|c| c.burst_affect_animation = true);
    f.advance();
    assert_eq!(f.t.burst_progress_ms, 150);
    assert_eq!(f.t.attack_timer_ms, 650, "frozen while the burst runs");
    f.t.burst_progress_ms = 0;
    f.advance();
    assert_eq!(
        f.t.burst_progress_ms, 0,
        "a burst timer at zero is not started"
    );
    assert_eq!(f.t.attack_timer_ms, 700, "and the column is skipped");
}
