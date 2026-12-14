//! The multi-target lookup (the crown-tower order check runs through SelectionChain, in
//! pathfinding_target_selection_chain.rs).

mod pathfinding_target_fixture;

use crsim_core::pathfinding::grid_entities::EntityRef;
use crsim_core::pathfinding::grid_entity_state::ATTACKING;
use crsim_core::pathfinding::target::attack_sequence_entry::AttackSequenceEntry;
use crsim_core::pathfinding::target::multi_target_lookup::lookup;
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use pathfinding_target_fixture::World;

struct Fixture {
    w: World,
    wizard: TargetingState,
    reference: EntityRef,
}

fn troop(w: &mut World, name: &str, id: i32, x: i32, y: i32) -> EntityRef {
    let mut e = World::entity(name, id, 1, x, y, 500);
    e.targetable = 1;
    w.add(
        e,
        Some(TargetingConfig::for_unit(
            1200, 5500, 500, 1200, 700, true, false,
        )),
    )
}

fn troop_ahead(w: &mut World, name: &str, id: i32, distance: i32) -> EntityRef {
    troop(w, name, id, 3500, 10000 + distance)
}

fn set_up() -> Fixture {
    let mut w = World::default();
    let mut unit = World::entity("wizard", 7, 0, 3500, 10000, 500);
    unit.state = ATTACKING;
    unit.targetable = 1;
    let owner = w.add(unit, None);
    // The Electro Wizard: the pick must lie within 6000 of the centre, the reach runs to 6500.
    let mut wizard = TargetingState::new(
        owner,
        TargetingConfig::for_unit(5000, 5500, 500, 1800, 1200, true, true),
    );
    let reference = troop(&mut w, "reference", 20, 2000, 12000);
    wizard.reference = Some(reference);
    Fixture {
        w,
        wizard,
        reference,
    }
}

impl Fixture {
    fn lookup(&mut self, index: i32) -> Option<EntityRef> {
        lookup(&self.wizard, index, &mut self.w)
    }
}

#[test]
fn the_nearest_other_candidate_is_the_pick() {
    let mut f = set_up();
    let far = troop_ahead(&mut f.w, "far", 21, 4500);
    let near = troop(&mut f.w, "near", 22, 4500, 10000);
    f.w.around.extend([f.reference, far, near]);
    assert_eq!(f.lookup(0), Some(near));
    assert_eq!(f.w.released, 1);
}

#[test]
fn a_remembered_candidate_is_preferred() {
    let mut f = set_up();
    let far = troop_ahead(&mut f.w, "far", 21, 4500);
    let near = troop(&mut f.w, "near", 22, 4500, 10000);
    f.w.around.extend([f.reference, near, far]);
    f.wizard.remembered_target_ids.extend([20, 21]);
    let remembers = AttackSequenceEntry {
        remember_multiple_targets: 1,
        ..AttackSequenceEntry::none()
    };
    f.wizard.config.attack_sequence_length = 2;
    f.wizard.config.attack_sequence_step_ids = Some(vec![0, 1].into());
    f.wizard.config.attack_sequence_entries = Some(vec![AttackSequenceEntry::none(), remembers].into());

    assert_eq!(f.lookup(0), Some(near), "index 0");
    f.wizard.attack_sequence_index = 1;
    assert_eq!(f.lookup(0), Some(far), "index 1");
}

#[test]
fn the_earlier_of_equals_stays() {
    let mut f = set_up();
    let left = troop(&mut f.w, "left", 21, 2500, 10000);
    let right = troop(&mut f.w, "right", 22, 4500, 10000);
    f.w.around.extend([left, right]);
    assert_eq!(f.lookup(0), Some(left));
}

#[test]
fn a_pick_beyond_the_attack_range_is_not_taken() {
    let mut f = set_up();
    let beyond = troop_ahead(&mut f.w, "beyond", 21, 6300);
    f.w.around.push(beyond);
    assert_eq!(f.lookup(0), None);
}

#[test]
fn a_candidate_beyond_the_reach_is_skipped() {
    let mut f = set_up();
    // A sight shorter than the range: the reach is 500 + 3000 + 500 = 4000 to the centre.
    f.wizard.config.sight_range = 3000;
    let outside = troop_ahead(&mut f.w, "outside", 21, 4200);
    f.w.around.push(outside);
    assert_eq!(f.lookup(0), None);
}

#[test]
fn a_hidden_candidate_is_skipped() {
    let mut f = set_up();
    let hidden = troop_ahead(&mut f.w, "hidden", 21, 2000);
    f.w.views[hidden.index()].hidden_countdown_ms = 100;
    f.w.around.push(hidden);
    assert_eq!(f.lookup(0), None);
}

#[test]
fn a_candidate_clipped_behind_is_skipped() {
    let mut f = set_up();
    // Reach 6500, clip 1000: more than 5500 behind is clipped; 5800 is inside the attack range.
    let behind = troop_ahead(&mut f.w, "behind", 21, -5800);
    f.w.around.push(behind);
    assert_eq!(f.lookup(0), None);
}

#[test]
fn a_candidate_inside_the_minimum_range_is_skipped() {
    let mut f = set_up();
    // Loop floor 500 + 2000 - 500 = 2000; the pick's own range test then wants 3000.
    f.wizard.config.minimum_range = 2000;
    let inside = troop_ahead(&mut f.w, "inside", 21, 1800);
    let outside = troop_ahead(&mut f.w, "outside", 22, 4000);
    f.w.around.extend([inside, outside]);
    assert_eq!(f.lookup(0), Some(outside));
}

#[test]
fn a_second_extra_target_skips_the_first_pick() {
    let mut f = set_up();
    let first = troop_ahead(&mut f.w, "first", 21, 1000);
    let second = troop_ahead(&mut f.w, "second", 22, 2000);
    let third = troop_ahead(&mut f.w, "third", 23, 3000);
    f.w.around.extend([first, second, third]);
    assert_eq!(f.lookup(0), Some(first));
    assert_eq!(f.lookup(1), Some(second));
    assert_eq!(
        f.lookup(2),
        Some(first),
        "index 2 skips index 1's pick alone, so the first is the pick again"
    );
}
