//! An action that, when it starts, schedules its true or its false branch by its condition (true
//! when none).

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::battle_action::ActionId;
use crate::battle::action::functions::IntSupplier;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "Filter", rename_all = "camelCase")]
pub struct Filter {
    pub row: ActionRow,
    pub condition: Option<IntSupplier>,
    pub on_true: Option<ActionId>,
    pub on_false: Option<ActionId>,
}

impl Filter {
    pub fn new(
        row: ActionRow,
        condition: Option<IntSupplier>,
        on_true: Option<ActionId>,
        on_false: Option<ActionId>,
    ) -> Self {
        Filter {
            row,
            condition,
            on_true,
            on_false,
        }
    }

    /// (the shorter overloads :44, :49 pass none)
    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        use crate::battle::action::action_holder as ah;
        let holds = self.condition.as_ref().is_none_or(|c| c.get_as_int(w) != 0);
        let branch = if holds { self.on_true } else { self.on_false };
        if let Some(branch) = branch {
            ah::schedule_with_context(
                w,
                holder,
                me.sibling(branch),
                ah::OWN_DELAY,
                false,
                instigator,
                context,
            );
        }
        None
    }
}
