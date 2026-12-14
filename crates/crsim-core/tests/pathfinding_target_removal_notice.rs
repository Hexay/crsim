//! The removal notice: what a targeting component does with the news that an
//! entity has left.

mod pathfinding_target_fixture;

use crsim_core::pathfinding::grid_entities::EntityRef;
use crsim_core::pathfinding::target::attack_sequence_entry::AttackSequenceEntry;
use crsim_core::pathfinding::target::removal_notice::entity_removed;
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use pathfinding_target_fixture::World;

fn knight() -> TargetingConfig {
    TargetingConfig::for_unit(1200, 5500, 500, 1200, 700, true, false)
}

struct Fixture {
    w: World,
    owner: EntityRef,
}

impl Fixture {
    fn new() -> Self {
        let mut w = World::default();
        let owner = w.add(World::entity("", 0, 0, 0, 0, 0), None);
        Fixture { w, owner }
    }

    fn attacking(&self, config: TargetingConfig, reference: EntityRef) -> TargetingState {
        let mut t = TargetingState::new(self.owner, config);
        t.reference = Some(reference);
        t.hit_started = true;
        t.attack_timer_ms = 1200;
        t.load_timer_ms = 700;
        t
    }

    fn view(&mut self, name: &str) -> EntityRef {
        self.w.add(World::entity(name, 0, 0, 0, 0, 0), None)
    }

    fn removed(&self, t: &mut TargetingState, removed: EntityRef, replacement: Option<EntityRef>) {
        entity_removed(t, removed, replacement, &self.w);
    }
}

#[test]
fn a_remembered_id_is_dropped() {
    let mut f = Fixture::new();
    let left = f.w.add(World::entity("", 21, 0, 0, 0, 0), None);
    let remembers = AttackSequenceEntry {
        remember_multiple_targets: 1,
        ..AttackSequenceEntry::none()
    };
    let remembering = TargetingConfig {
        attack_sequence_entries: Some(vec![AttackSequenceEntry::none(), remembers].into()),
        ..knight()
    };
    let tower = f.view("tower");
    let mut t = f.attacking(remembering, tower);
    t.remembered_target_ids.extend([20, 21, 22, 21]);
    f.removed(&mut t, left, None);
    assert_eq!(t.remembered_target_ids, vec![20, 22, 21]);

    let tower = f.view("tower");
    let mut plain = f.attacking(knight(), tower);
    plain.remembered_target_ids.extend([20, 21]);
    f.removed(&mut plain, left, None);
    assert_eq!(plain.remembered_target_ids, vec![20, 21]);
}

#[test]
fn a_plain_unit_starts_the_target_lost_countdown() {
    let mut f = Fixture::new();
    let tower = f.view("tower");
    let mut t = f.attacking(knight(), tower);
    f.removed(&mut t, tower, None);
    assert_eq!(t.reference, None);
    assert_eq!(t.target_lost_timer_ms, 1);
    assert_eq!(t.attack_timer_ms, 1200, "the attack keeps running");
    assert_eq!(t.load_timer_ms, 700);
    assert!(
        t.hit_started,
        "the notice does not touch the hit-started flag"
    );
}

#[test]
fn an_unrelated_removal_changes_nothing() {
    let mut f = Fixture::new();
    let tower = f.view("tower");
    let other = f.view("other");
    let mut t = f.attacking(knight(), tower);
    f.removed(&mut t, other, None);
    assert_eq!(t.reference, Some(tower));
    assert_eq!(t.target_lost_timer_ms, 0);

    let mut idle = f.attacking(knight(), tower);
    idle.attack_timer_ms = 0;
    f.removed(&mut idle, tower, None);
    assert_eq!(idle.reference, None);
    assert_eq!(idle.target_lost_timer_ms, 0, "no attack was running");
}

#[test]
fn a_reference_kept_with_pending_damage_is_dropped_without_the_load() {
    let mut f = Fixture::new();
    let tower = f.view("tower");
    let mut t = f.attacking(knight(), tower);
    t.kept_by_pending_damage_check = true;
    f.removed(&mut t, tower, None);
    assert_eq!(t.reference, None);
    assert!(!t.kept_by_pending_damage_check);
    assert_eq!(t.target_lost_timer_ms, 0);
}

#[test]
fn load_after_retarget_reloads() {
    let mut f = Fixture::new();
    let tower = f.view("tower");
    let config = TargetingConfig {
        load_after_retarget: true,
        ..knight()
    };
    let mut t = f.attacking(config, tower);
    t.load_timer_ms = 100;
    f.removed(&mut t, tower, None);
    assert_eq!(t.reference, None);
    assert_eq!(t.attack_timer_ms, 0);
    assert_eq!(t.load_timer_ms, 700);
    assert_eq!(t.target_lost_timer_ms, 0);
}

#[test]
fn load_first_hit_credits() {
    let mut f = Fixture::new();
    let tower = f.view("tower");
    let config = TargetingConfig {
        load_first_hit: true,
        ..knight()
    };
    let mut t = f.attacking(config.clone(), tower);
    t.attack_timer_ms = 300;
    f.removed(&mut t, tower, None);
    assert_eq!(t.attack_timer_ms, 0);
    assert_eq!(t.load_timer_ms, 400);

    let mut late = f.attacking(config, tower);
    late.attack_timer_ms = 1000;
    f.removed(&mut late, tower, None);
    assert_eq!(late.load_timer_ms, 0);
}

#[test]
fn a_replacement_takes_the_place() {
    let mut f = Fixture::new();
    let tower = f.view("tower");
    let successor = f.view("successor");
    let mut t = f.attacking(knight(), tower);
    t.previous_reference = Some(tower);
    f.removed(&mut t, tower, Some(successor));
    assert_eq!(t.reference, Some(successor));
    assert_eq!(t.previous_reference, None);
    assert_eq!(t.target_lost_timer_ms, 1, "the retarget load still runs");
}

#[test]
fn the_countdown_has_three_more_guards() {
    let mut f = Fixture::new();
    let tower = f.view("tower");
    let mut burst = f.attacking(knight(), tower);
    burst.burst_progress_ms = 50;
    f.removed(&mut burst, tower, None);
    assert_eq!(burst.target_lost_timer_ms, 0);

    let mut suspended = f.attacking(knight(), tower);
    suspended.visit_suspended = true;
    f.removed(&mut suspended, tower, None);
    assert_eq!(suspended.target_lost_timer_ms, 0);

    let overridden_config = TargetingConfig {
        override_attack_finish_time: true,
        ..knight()
    };
    let mut overridden = f.attacking(overridden_config, tower);
    f.removed(&mut overridden, tower, None);
    assert_eq!(overridden.target_lost_timer_ms, 0);
}
