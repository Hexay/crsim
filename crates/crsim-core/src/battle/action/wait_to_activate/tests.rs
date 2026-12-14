//! ActionHolderTest's WithDuration and WaitToActivate cases (the rest: battle_action/tests/holder.rs),
//! and the bare holders interval/tests.rs shares.

use crate::battle::action::action_holder::{self, ActionHolder, Listener, pending_pass, run_pass};
use crate::battle::action::action_ref::{ActionRef, TreeId};
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::probe::{self, ProbeGate, STARTED, take_events};
use crate::battle::action::battle_action::{Action, ActionId, ActionTree, InTree};
use crate::battle::action::functions::IntSupplier;
use crate::battle::action::inert_action::InertAction;
use crate::battle::action::wait_to_activate::WaitToActivate;
use crate::battle::action::with_duration::WithDuration;
use crate::battle::entity_actions::{PHASE_POST_COMPONENT_TICK, PHASE_POST_TICK_INIT};
use crate::battle::unit::action_owner_entity::ActionOwnerEntity;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::pathfinding::grid::tile_map::TileMap;
use crate::pathfinding::grid_entities::EntityRef;

const INACTIVE: i64 = 1 << 20;
const ACTIVATING: i64 = 1 << 21;

pub(crate) fn world() -> BattleWorld {
    probe::reset();
    BattleWorld::new(TileMap::standard_1v1())
}

/// `new ActionHolder()` with its listener, on a fresh ownerless action-owner slot.
pub(crate) fn holder(w: &mut BattleWorld, listener: Listener) -> EntityRef {
    let me = EntityRef(u32::try_from(w.slots.len()).expect("few slots"));
    let mut owner = ActionOwnerEntity::new(w, me, "owner".into(), 0, 0, 0, 0);
    owner.action_holder = ActionHolder::new(None, false);
    owner.action_holder.listener = listener;
    w.slots.push(Slot::ActionOwner(Box::new(owner)));
    me
}

pub(crate) fn adopt(w: &mut BattleWorld, tree: ActionTree) -> TreeId {
    w.adopt(InTree {
        tree,
        value: ActionId(0),
    })
    .tree
}

fn tags(w: &BattleWorld, h: EntityRef) -> i64 {
    action_holder::holder(w, h).expect("a holder").tags()
}

#[test]
fn a_finished_run_keeps_its_tags_until_the_next_run_pass() {
    let mut w = world();
    let mut t = ActionTree::default();
    let run = t.push(Action::WithDuration(WithDuration::named("run", 100, ACTIVATING, None)));
    let tr = adopt(&mut w, t);
    let h = holder(&mut w, Listener::Probe(STARTED));
    action_holder::schedule(&mut w, h, ActionRef::new(tr, run), 0);
    pending_pass(&mut w, h, PHASE_POST_TICK_INIT);
    assert_eq!(tags(&w, h), ACTIVATING);

    run_pass(&mut w, h, 0);
    run_pass(&mut w, h, 1);
    assert!(!action_holder::holder(&w, h).expect("a holder").running[0].finished);
    run_pass(&mut w, h, 2);
    assert!(action_holder::holder(&w, h).expect("a holder").running[0].finished);
    assert_eq!(tags(&w, h), ACTIVATING, "finished, still listed");

    run_pass(&mut w, h, 3);
    assert!(action_holder::holder(&w, h).expect("a holder").running.is_empty());
    assert_eq!(tags(&w, h), 0);
}

#[test]
fn a_wait_ends_on_the_step_its_condition_holds() {
    let mut w = world();
    let mut t = ActionTree::default();
    let effect = t.push(Action::InertAction(InertAction::new(ActionRow::named("effect"))));
    let activating = t.push(Action::WithDuration(WithDuration::named(
        "activating",
        3300,
        ACTIVATING,
        Some(effect),
    )));
    let wait = t.push(Action::WaitToActivate(WaitToActivate::with_condition(
        "wait",
        IntSupplier::Probe(ProbeGate::Flag),
        Some(activating),
        INACTIVE,
    )));
    let tr = adopt(&mut w, t);
    let h = holder(&mut w, Listener::Probe(STARTED));
    action_holder::schedule(&mut w, h, ActionRef::new(tr, wait), 0);
    pending_pass(&mut w, h, PHASE_POST_TICK_INIT);
    run_pass(&mut w, h, 0);
    assert_eq!(tags(&w, h), INACTIVE);

    probe::set_flag(true);
    run_pass(&mut w, h, 1);
    assert_eq!(take_events(), ["wait@1"]);
    pending_pass(&mut w, h, PHASE_POST_COMPONENT_TICK);

    assert_eq!(take_events(), ["activating@2", "effect@2"]);
    assert_eq!(tags(&w, h), INACTIVE | ACTIVATING);
    run_pass(&mut w, h, 2);
    assert_eq!(tags(&w, h), ACTIVATING);
}
