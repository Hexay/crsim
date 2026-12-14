//! The evolved Dart Goblin's dart choice, its starting action: picks the projectile each of the
//! unit's hits launches.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::battle_action::ActionId;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "BlowdartDartSelect", rename_all = "camelCase")]
pub struct BlowdartDartSelect {
    /// A BlowdartController.
    pub controller: ActionId,
    pub special_projectile: String,
    pub row: ActionRow,
}

impl BlowdartDartSelect {
    pub fn new(row: ActionRow, controller: ActionId, special_projectile: String) -> Self {
        BlowdartDartSelect {
            controller,
            special_projectile,
            row,
        }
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
        let owner = ah::owner(w, holder).expect("an owned holder");
        ao::blowdart_dart_select(w, owner, me, instigator)
    }
}
