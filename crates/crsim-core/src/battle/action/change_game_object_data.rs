//! An action that swaps its owner's character row, or its projectile row, for another.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "ChangeGameObjectData", rename_all = "camelCase")]
pub struct ChangeGameObjectData {
    /// None for a projectile row's swap.
    pub new_character_data: Option<String>,
    pub reset_target: bool,
    /// None for a character row's swap.
    pub new_projectile_data: Option<String>,
    pub row: ActionRow,
}

impl ChangeGameObjectData {
    /// A character row's swap.
    pub fn new(row: ActionRow, new_character_data: String, reset_target: bool) -> Self {
        ChangeGameObjectData::with_projectile(row, Some(new_character_data), reset_target, None)
    }

    pub fn with_projectile(
        row: ActionRow,
        new_character_data: Option<String>,
        reset_target: bool,
        new_projectile_data: Option<String>,
    ) -> Self {
        ChangeGameObjectData {
            new_character_data,
            reset_target,
            new_projectile_data,
            row,
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        use crate::battle::action::{action_holder as ah, action_owner as ao};
        let owner = ah::owner(w, holder).expect("an owned holder");
        if let Some(projectile) = &self.new_projectile_data {
            ao::change_projectile_data(w, owner, projectile);
        } else {
            // Gotcha: a missing row is handed on as ""; it names no row, so the lookup fails downstream.
            let row = self.new_character_data.as_deref().unwrap_or("");
            ao::change_data(w, owner, row, self.reset_target);
        }
        None
    }
}
