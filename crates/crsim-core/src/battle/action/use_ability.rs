//! Client 17.456 ActionUseAbility: its owner casts its own ability (character_entity::use_ability).

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "UseAbility", rename_all = "camelCase")]
pub struct UseAbility {
    pub row: ActionRow,
}

impl UseAbility {
    pub fn new(row: ActionRow) -> Self {
        UseAbility { row }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        use crate::battle::action::{action_holder as ah, action_owner as ao};
        let Some(owner) = ah::owner(w, holder) else {
            crate::refuse!("ActionUseAbility on a holder without an owner, not modelled");
        };
        ao::use_ability(w, owner, me, instigator);
        None
    }
}
