//! The holder's scheduling and run rules, one at a time. Left out: the battle holder's in-pass
//! flag (EntityHolder's flag is private to its passes) and the WithDuration/WaitToActivate cases
//! (another owner's runs).

use super::*;
use crate::battle::action::action_holder::{instigator_left, pending_pass};
use crate::battle::action::battle_action::probe::{DROPPED, STARTED, take, take_events};
use crate::battle::action::inert_action::InertAction;
use crate::battle::entity_actions::{PHASE_POST_COMPONENT_TICK, PHASE_POST_TICK_INIT};

fn inert(tree: &mut ActionTree, row: ActionRow) -> ActionId {
    tree.push(Action::InertAction(InertAction::new(row)))
}

#[test]
fn the_pending_pass_swaps_the_last_entry_in() {
    let mut w = world();
    let mut t = ActionTree::default();
    let ids: Vec<ActionId> = ["a", "b", "c", "d"].iter().map(|n| inert(&mut t, ActionRow::named(*n))).collect();
    let tr = adopt(&mut w, t);
    let h = holder(&mut w, Listener::Probe(STARTED));
    for id in ids {
        action_holder::schedule(&mut w, h, at(tr, id), 0);
    }
    pending_pass(&mut w, h, PHASE_POST_TICK_INIT);
    assert_eq!(take_events(), strs(&["a@1", "d@1", "c@1", "b@1"]));
}

#[test]
fn a_zero_delay_action_starts_at_once_only_inside_a_pending_pass() {
    let mut w = world();
    let mut t = ActionTree::default();
    let later = inert(&mut t, ActionRow::named("later"));
    let scheduler = probe(&mut t, ActionRow::named("scheduler"), |p| p.schedules = Some(later));
    let tr = adopt(&mut w, t);
    let h = holder(&mut w, Listener::Probe(STARTED));

    action_holder::schedule(&mut w, h, at(tr, scheduler), 0);
    pending_pass(&mut w, h, PHASE_POST_TICK_INIT);
    assert_eq!(take_events(), strs(&["later@1", "scheduler@1"]));

    action_holder::schedule(&mut w, h, at(tr, later), 0);
    assert!(take_events().is_empty());
    pending_pass(&mut w, h, PHASE_POST_COMPONENT_TICK);
    assert_eq!(take_events(), strs(&["later@2"]));
}

#[test]
fn a_delayed_entry_waits_out_its_ticks() {
    let mut w = world();
    let mut t = ActionTree::default();
    let delayed = inert(&mut t, ActionRow::named("delayed"));
    let tr = adopt(&mut w, t);
    let h = holder(&mut w, Listener::Probe(STARTED));
    action_holder::schedule(&mut w, h, at(tr, delayed), 100);
    pending_pass(&mut w, h, PHASE_POST_TICK_INIT);
    action_holder::end_of_tick(&mut w, h);
    pending_pass(&mut w, h, PHASE_POST_TICK_INIT);
    assert!(take_events().is_empty());
    action_holder::end_of_tick(&mut w, h);
    pending_pass(&mut w, h, PHASE_POST_TICK_INIT);
    assert_eq!(take_events(), strs(&["delayed@1"]));
}

#[test]
fn an_instigator_leaving_drops_its_pending_entries() {
    let mut w = world();
    let mut t = ActionTree::default();
    let a = inert(&mut t, ActionRow::named("A"));
    let b = inert(&mut t, ActionRow::named("B"));
    let mut c_row = ActionRow::named("C");
    c_row.abort_if_instigator_dies = false;
    let c = inert(&mut t, c_row);
    let d = inert(&mut t, ActionRow::named("D"));
    let tr = adopt(&mut w, t);
    let h = holder(&mut w, Listener::Probe(DROPPED));
    let leaving = holder(&mut w, Listener::None);
    let other = holder(&mut w, Listener::None);
    action_holder::schedule_caused(&mut w, h, at(tr, a), 100, false, Some(leaving));
    action_holder::schedule_caused(&mut w, h, at(tr, b), 100, false, Some(other));
    action_holder::schedule_caused(&mut w, h, at(tr, c), 100, false, Some(leaving));
    action_holder::schedule_caused(&mut w, h, at(tr, d), 150, false, Some(leaving));

    instigator_left(&mut w, h, leaving);
    assert_eq!(take_events(), strs(&["A 2", "D 3"]));
    let names: Vec<String> = queue(&w, h).iter().map(|q| q.split(' ').next().expect("a name").to_owned()).collect();
    assert_eq!(names, strs(&["C", "B"]), "the last swapped into each dropped place");

    let nobody = holder(&mut w, Listener::None);
    instigator_left(&mut w, h, nobody);
    assert_eq!(queue(&w, h).len(), 2, "an entity that caused nothing drops nothing");
}

#[test]
fn an_action_keeps_the_causes_point_as_it_was_scheduled() {
    let mut w = world();
    let mut t = ActionTree::default();
    let push = probe(&mut t, ActionRow::named("push"), |p| p.cause_x = true);
    let tr = adopt(&mut w, t);
    let cause = holder_at(&mut w, Listener::None, true, 100);
    let h = holder(&mut w, Listener::None);

    action_holder::schedule_caused(&mut w, h, at(tr, push), 0, false, Some(cause));
    w.aoo_mut(cause).x = 900;
    pending_pass(&mut w, h, PHASE_POST_TICK_INIT);
    action_holder::schedule_caused(&mut w, h, at(tr, push), 0, true, Some(cause));
    assert_eq!(take(), strs(&["100", "900"]));
}
