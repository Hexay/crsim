//! An action that marks its owner's ability as delivered.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "AbilityDelivered", rename_all = "camelCase")]
pub struct AbilityDelivered {
    pub row: ActionRow,
}

impl AbilityDelivered {
    pub fn new(row: ActionRow) -> Self {
        AbilityDelivered { row }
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
        if let Some(owner) = ah::owner(w, holder) {
            ao::ability_delivered(w, owner);
        }
        None
    }
}
