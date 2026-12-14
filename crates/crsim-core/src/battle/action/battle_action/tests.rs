//! The action runtime tests (runtime, holder, context), over
//! holders on bare action-owner slots and trees of probe rows (battle_action::probe).
//! Split: tests/runtime.rs, tests/holder.rs and tests/context.rs.

mod context;
mod holder;
mod runs;
mod runtime;

use super::probe::{self, Probe};
use super::{Action, ActionId, ActionTree, InTree};
use crate::battle::action::action_holder::{self, ActionHolder, Listener};
use crate::battle::action::action_ref::{ActionRef, TreeId};
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::action_owner_entity::ActionOwnerEntity;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::pathfinding::grid::tile_map::TileMap;
use crate::pathfinding::grid_entities::EntityRef;

fn world() -> BattleWorld {
    probe::reset();
    BattleWorld::new(TileMap::standard_1v1())
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

/// ActionRuntimeTest.Row: a recording row, its phase PHASE_POST_TICK_INIT unless set.
fn row(tree: &mut ActionTree, name: &str, set: impl FnOnce(&mut Probe)) -> ActionId {
    let mut r = ActionRow::named(name);
    r.phase = 1;
    probe(tree, r, |p| {
        p.logs = true;
        set(p);
    })
}

/// ActionRuntimeTest.holder(): its listener records the run pass's stops and removals.
fn runtime_holder(w: &mut BattleWorld) -> EntityRef {
    holder(w, Listener::Probe(probe::RUNTIME))
}

/// ActionRuntimeTest.schedule: the row's own delay, starting at once if due.
fn schedule(w: &mut BattleWorld, h: EntityRef, action: ActionRef) {
    action_holder::schedule_immediate(w, h, action, action_holder::OWN_DELAY, true);
}

/// `new ActionHolder()` (owned: `new ActionHolder(owner)`), answering for its own passes, on a
/// fresh action-owner slot standing at `x`.
fn holder_at(w: &mut BattleWorld, listener: Listener, owned: bool, x: i32) -> EntityRef {
    let me = EntityRef(u32::try_from(w.slots.len()).expect("few slots"));
    let mut owner = ActionOwnerEntity::new(w, me, "owner".into(), 0, x, 0, 0);
    owner.action_holder = ActionHolder::new(owned.then_some(me), false);
    owner.action_holder.listener = listener;
    w.slots.push(Slot::ActionOwner(Box::new(owner)));
    me
}

fn holder(w: &mut BattleWorld, listener: Listener) -> EntityRef {
    holder_at(w, listener, false, 0)
}

/// Adopts a tree; its actions are then `TreeId` siblings by their push ids.
fn adopt(w: &mut BattleWorld, tree: ActionTree) -> TreeId {
    w.adopt(InTree {
        tree,
        value: ActionId(0),
    })
    .tree
}

fn probe(tree: &mut ActionTree, row: ActionRow, set: impl FnOnce(&mut Probe)) -> ActionId {
    let mut p = Probe::new(row);
    set(&mut p);
    tree.push(Action::Probe(p))
}

fn at(tree: TreeId, id: ActionId) -> ActionRef {
    ActionRef::new(tree, id)
}

fn name(w: &BattleWorld, action: ActionRef) -> String {
    w.tree(action.tree).get(action.id).name().to_owned()
}

/// `queue(holder)`: each queued action's name and ticks left.
fn queue(w: &BattleWorld, h: EntityRef) -> Vec<String> {
    let queued = action_holder::holder(w, h).expect("a holder").queued();
    queued.iter().map(|q| format!("{} {}", name(w, q.action), q.ticks)).collect()
}

/// `running(holder)`: each listed run's row name.
fn running(w: &BattleWorld, h: EntityRef) -> Vec<String> {
    let holder = action_holder::holder(w, h).expect("a holder");
    holder.running.iter().map(|i| name(w, i.action)).collect()
}
