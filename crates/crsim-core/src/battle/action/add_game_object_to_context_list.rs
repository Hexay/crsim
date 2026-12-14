//! 17.456: ActionAddGameObjectToContextList appends its holder's owner to the list its context's
//! main board holds under Key (libg run 0x118dbbc).

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "AddGameObjectToContextList", rename_all = "camelCase")]
pub struct AddGameObjectToContextList {
    pub row: ActionRow,
    pub key: i32,
}

impl AddGameObjectToContextList {
    pub fn new(row: ActionRow, key: i32) -> Self {
        AddGameObjectToContextList { row, key }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let context = context?;
        let owner = action_holder::owner(w, holder).expect("AddGameObjectToContextList runs on an owner");
        w.context_mut(context).push_listed(self.key, owner);
        None
    }
}
