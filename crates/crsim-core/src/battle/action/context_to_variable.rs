//! An action that copies a value of the context it carries into one of its owner's variables.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "ContextToVariable", rename_all = "camelCase")]
pub struct ContextToVariable {
    pub row: ActionRow,
    pub from_scratch: bool,
    pub key: i32,
    pub default_value: i32,
    /// The owner's variable written, or `set_variable::NO_VARIABLE`.
    pub variable_key: i32,
}

impl ContextToVariable {
    pub fn new(
        row: ActionRow,
        from_scratch: bool,
        key: i32,
        default_value: i32,
        variable_key: i32,
    ) -> Self {
        ContextToVariable {
            row,
            from_scratch,
            key,
            default_value,
            variable_key,
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        use crate::battle::action::{action_holder as ah, action_owner as ao, set_variable};
        let context = context?;
        if self.variable_key == set_variable::NO_VARIABLE {
            return None;
        }
        let owner = ah::owner(w, holder)?;
        let value = w.context(context).read_board(self.from_scratch, self.key);
        ao::set_variable(w, owner, self.variable_key, value.unwrap_or(self.default_value));
        None
    }
}
