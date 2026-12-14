//! An action that sets one of its owner's variables to its value.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::functions::IntSupplier;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

pub const NO_VARIABLE: i32 = -1;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "SetVariable", rename_all = "camelCase")]
pub struct SetVariable {
    pub row: ActionRow,
    pub value: Option<IntSupplier>,
    pub key: i32,
}

impl SetVariable {
    pub fn new(row: ActionRow, value: Option<IntSupplier>, key: i32) -> Self {
        SetVariable { row, value, key }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder);
        let owner = owner.filter(|_| self.key != NO_VARIABLE)?;
        let value = self
            .value
            .as_ref()
            .expect("SetVariable has a value")
            .get_as_int(w);
        action_owner::set_variable(w, owner, self.key, value);
        None
    }
}
