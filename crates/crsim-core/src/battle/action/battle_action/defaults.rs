//! BattleAction's column defaults (RowAction's, from the row) and the classes that override
//! them; a cycle reference answers as its row, except readsCause, which CycleReference does not
//! delegate. Generated.

use super::{Action, ActionId, ActionTree};
use crate::battle::action::functions::IntSupplier;
use crate::battle::action::row_action;

fn row_of(tree: &ActionTree, id: ActionId) -> &Action {
    tree.get(tree.resolve(id))
}

pub fn phase(tree: &ActionTree, id: ActionId) -> i32 {
    row_action::phase(row_of(tree, id).row().expect("a row action"))
}

pub fn delay_ms(tree: &ActionTree, id: ActionId) -> i32 {
    row_action::delay_ms(row_of(tree, id).row().expect("a row action"))
}

pub fn singleton(tree: &ActionTree, id: ActionId) -> bool {
    row_action::singleton(row_of(tree, id).row().expect("a row action"))
}

pub fn next_action(tree: &ActionTree, id: ActionId) -> Option<ActionId> {
    row_action::next_action(row_of(tree, id).row().expect("a row action"))
}

pub fn next_action_wait(tree: &ActionTree, id: ActionId) -> bool {
    row_action::next_action_wait(row_of(tree, id).row().expect("a row action"))
}

pub fn tags(tree: &ActionTree, id: ActionId) -> i64 {
    row_action::tags(row_of(tree, id).row().expect("a row action"))
}

pub fn execute_if(tree: &ActionTree, id: ActionId) -> Option<&IntSupplier> {
    row_action::execute_if(row_of(tree, id).row().expect("a row action"))
}

pub fn force_stop_if(tree: &ActionTree, id: ActionId) -> Option<&IntSupplier> {
    row_action::force_stop_if(row_of(tree, id).row().expect("a row action"))
}

pub fn abort_if_instigator_dies(tree: &ActionTree, id: ActionId) -> bool {
    row_action::abort_if_instigator_dies(row_of(tree, id).row().expect("a row action"))
}

pub fn paused_if(tree: &ActionTree, id: ActionId) -> Option<&IntSupplier> {
    row_action::paused_if(row_of(tree, id).row().expect("a row action"))
}

pub fn reads_cause(tree: &ActionTree, id: ActionId) -> bool {
    match tree.get(id) {
        Action::SpawnCharacters(a) => a.reads_cause(),
        Action::SpawnProjectile(a) => a.reads_cause(),
        _ => true,
    }
}

pub fn reads_side_alone_cause(tree: &ActionTree, id: ActionId) -> bool {
    match tree.get(id) {
        Action::RunIfInstigatorMatches(a) => a.reads_side_alone_cause(),
        _ => reads_cause(tree, id),
    }
}
