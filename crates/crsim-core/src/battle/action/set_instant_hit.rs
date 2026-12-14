//! An action that makes its owner's next hit instant.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "SetInstantHit", rename_all = "camelCase")]
pub struct SetInstantHit {
    pub row: ActionRow,
}

impl SetInstantHit {
    pub fn new(row: ActionRow) -> Self {
        SetInstantHit { row }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder).expect("SetInstantHit runs on an owner");
        action_owner::set_instant_hit(w, owner);
        None
    }
}
