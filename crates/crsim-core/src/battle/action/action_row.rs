//! The columns every action row shares, whatever its class: its name, the pass that starts it,
//! its own delay, whether a second start re-triggers its run, the action chained to it and when,
//! the tags its run sets, and its three gates.

use serde::Serialize;

use super::battle_action::{ANY_PHASE, ActionId};
use super::functions::IntSupplier;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "ActionRow", rename_all = "camelCase")]
pub struct ActionRow {
    pub name: String,
    pub phase: i32,
    pub delay_ms: i32,
    pub singleton: bool,
    pub next_action: Option<ActionId>,
    pub next_action_wait: bool,
    pub tags: i64,
    pub execute_if: Option<IntSupplier>,
    pub force_stop_if: Option<IntSupplier>,
    pub paused_if: Option<IntSupplier>,
    pub abort_if_instigator_dies: bool,
}

impl ActionRow {
    /// `ActionRow.builder()`: a queued run aborts when its cause leaves.
    pub fn builder(name: impl Into<String>) -> ActionRow {
        ActionRow {
            name: name.into(),
            phase: ANY_PHASE,
            delay_ms: 0,
            singleton: false,
            next_action: None,
            next_action_wait: false,
            tags: 0,
            execute_if: None,
            force_stop_if: None,
            paused_if: None,
            abort_if_instigator_dies: true,
        }
    }

    /// `ActionRow.named`: a row with a name and every other column left out.
    pub fn named(name: impl Into<String>) -> ActionRow {
        ActionRow::builder(name)
    }
}
