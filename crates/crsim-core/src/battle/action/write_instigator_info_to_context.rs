//! An action that writes its cause's hit points and shield, at the row's level, into the context it
//! carries.

use serde::Serialize;

use crate::battle::action::action_context;
use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

/// The key that stands for none: a key the row leaves out.
pub const NO_KEY: i32 = 0;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "WriteInstigatorInfoToContext",
    rename_all = "camelCase"
)]
pub struct WriteInstigatorInfoToContext {
    pub row: ActionRow,
    pub to_scratch: bool,
    pub hitpoints_key: i32,
    pub shield_key: i32,
    pub level_index: i32,
}

impl WriteInstigatorInfoToContext {
    pub fn new(
        row: ActionRow,
        to_scratch: bool,
        hitpoints_key: i32,
        shield_key: i32,
        level_index: i32,
    ) -> Self {
        WriteInstigatorInfoToContext {
            row,
            to_scratch,
            hitpoints_key,
            shield_key,
            level_index,
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        _holder: EntityRef,
        instigator: Option<EntityRef>,
        context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let context = context?;
        if self.hitpoints_key == NO_KEY && self.shield_key == NO_KEY {
            return None;
        }
        let cause = instigator.and_then(|i| action_holder::owner(w, i))?;
        let values = action_owner::context_hitpoints(w, cause, self.level_index);
        if self.hitpoints_key != NO_KEY {
            w.context_mut(context)
                .write(self.to_scratch, self.hitpoints_key, values[0]);
        }
        if self.shield_key != NO_KEY {
            w.context_mut(context)
                .write(self.to_scratch, self.shield_key, values[1]);
        }
        None
    }
}

/// `ActionRows.contextKey`: the hash of a context key column's name, or none for an empty name.
pub fn context_key(name: &str) -> i32 {
    if name.is_empty() {
        NO_KEY
    } else {
        action_context::key(name)
    }
}
