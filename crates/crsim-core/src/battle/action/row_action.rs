//! An action whose shared columns come from its row: the BattleAction defaults every row class
//! answers from `ActionRow` (battle_action::Action's dispatch falls back to these).

use super::action_row::ActionRow;
use super::battle_action::ActionId;
use super::functions::IntSupplier;

pub fn name(row: &ActionRow) -> &str {
    &row.name
}

pub fn phase(row: &ActionRow) -> i32 {
    row.phase
}

pub fn delay_ms(row: &ActionRow) -> i32 {
    row.delay_ms
}

pub fn singleton(row: &ActionRow) -> bool {
    row.singleton
}

pub fn next_action(row: &ActionRow) -> Option<ActionId> {
    row.next_action
}

pub fn next_action_wait(row: &ActionRow) -> bool {
    row.next_action_wait
}

pub fn tags(row: &ActionRow) -> i64 {
    row.tags
}

pub fn execute_if(row: &ActionRow) -> Option<&IntSupplier> {
    row.execute_if.as_ref()
}

pub fn force_stop_if(row: &ActionRow) -> Option<&IntSupplier> {
    row.force_stop_if.as_ref()
}

pub fn paused_if(row: &ActionRow) -> Option<&IntSupplier> {
    row.paused_if.as_ref()
}

pub fn abort_if_instigator_dies(row: &ActionRow) -> bool {
    row.abort_if_instigator_dies
}
