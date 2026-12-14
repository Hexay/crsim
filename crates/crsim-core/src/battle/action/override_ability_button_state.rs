//! An action that writes a champion's ability button state, once or, persistent, every step.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::Action;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "OverrideAbilityButtonState",
    rename_all = "camelCase"
)]
pub struct OverrideAbilityButtonState {
    pub row: ActionRow,
    pub champion: String,
    pub state: i32,
    pub reset_charges: bool,
    pub persistent: bool,
}

impl OverrideAbilityButtonState {
    pub fn new(
        row: ActionRow,
        champion: String,
        state: i32,
        reset_charges: bool,
        persistent: bool,
    ) -> Self {
        OverrideAbilityButtonState {
            row,
            champion,
            state,
            reset_charges,
            persistent,
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder).expect("the holder's owner");
        action_owner::perform_ability_button_override(w, owner, me);
        if !self.persistent {
            return None;
        }
        let run = Run::OverrideAbilityButtonStateRun(Box::default());
        Some(ActionInstance::new(w, me, run))
    }

    pub fn write(&self, w: &mut BattleWorld, me: ActionRef, holder: EntityRef) {
        let owner = action_holder::owner(w, holder).expect("the holder's owner");
        action_owner::override_ability_button(w, owner, me);
    }
}

/// The anonymous persistent run of `OverrideAbilityButtonState.start` :77.
#[derive(Clone, Debug, Default)]
pub struct OverrideAbilityButtonStateRun;

impl OverrideAbilityButtonStateRun {
    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let me = instance::action(w, holder, serial);
        let tree = w.tree(me.tree);
        let Action::OverrideAbilityButtonState(a) = tree.get(me.id) else {
            unreachable!("an OverrideAbilityButtonState run's action is an OverrideAbilityButtonState")
        };
        a.write(w, me, holder);
    }
}

// TODO: share with `champion_controller::STATE_NAMES`, which duplicates this table.
const STATE_NAMES: [&str; 15] = [
    "ChampionUnknown",
    "ChampionAbsent",
    "Ready",
    "ChampionDeploying",
    "LimitedAvailability",
    "ERR_START",
    "AllChargesConsumed",
    "ChampionPending",
    "OnCooldown",
    "NotEnoughElixir",
    "ChampionCasting",
    "Disabled",
    "TemporarilyUnavailable",
    "NoYetAvailable",
    "ERR_MAX",
];

/// `ChampionController.UNKNOWN`.
const UNKNOWN: i32 = 0;

/// `ChampionController.stateNamed`: a button state's index by its name, UNKNOWN for another name.
pub fn state_named(name: &str) -> i32 {
    let index = STATE_NAMES
        .iter()
        .position(|s| *s == name)
        .map_or(-1, |i| i as i32);
    index.max(UNKNOWN)
}
