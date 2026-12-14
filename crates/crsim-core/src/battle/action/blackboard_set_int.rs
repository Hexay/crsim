//! An action that writes its Value expression into the context it carries, under its key.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::functions::IntSupplier;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "BlackboardSetInt", rename_all = "camelCase")]
pub struct BlackboardSetInt {
    pub row: ActionRow,
    pub to_scratch: bool,
    pub key: i32,
    pub value: Option<IntSupplier>,
}

impl BlackboardSetInt {
    pub fn new(row: ActionRow, to_scratch: bool, key: i32, value: Option<IntSupplier>) -> Self {
        BlackboardSetInt {
            row,
            to_scratch,
            key,
            value,
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        _holder: EntityRef,
        _instigator: Option<EntityRef>,
        context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let context = context?;
        let value = self.value.as_ref().map_or(0, |v| v.get_as_int(w));
        w.context_mut(context).write(self.to_scratch, self.key, value);
        None
    }
}
