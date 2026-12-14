//! An action that kills its owner, scheduling its kill action first.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::ActionId;
use crate::battle::data::client_17_456;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "Kill", rename_all = "camelCase")]
pub struct Kill {
    pub row: ActionRow,
    pub on_kill_action: Option<ActionId>,
}

impl Kill {
    pub fn new(row: ActionRow, on_kill_action: Option<ActionId>) -> Self {
        Kill {
            row,
            on_kill_action,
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
        let owner = action_holder::owner(w, holder);
        if let Some(o) = owner
            && action_owner::action_area_effect(w, o)
        {
            let later = w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()));
            if !later || self.on_kill_action.is_some() || w.aoe(o).data.on_life_time_end_action.is_some() {
                crate::refuse!(
                    "{} kills an area effect, whose end by a kill is not modelled",
                    self.row.name
                );
            }
            // 17.456 (craft SVA t4138: Skeleton_chaos_1_aeo_controller_kill): the area effect ends.
            w.aoe_mut(o).end();
            return None;
        }
        let owner = owner?;
        action_owner::action_hit_points(w, owner)?;
        if let Some(on_kill) = self.on_kill_action {
            action_holder::schedule_caused(
                w,
                holder,
                me.sibling(on_kill),
                OWN_DELAY,
                false,
                Some(holder),
            );
        }
        let killer = instigator.and_then(|i| action_holder::owner(w, i));
        action_owner::kill_by(w, owner, killer);
        None
    }
}
