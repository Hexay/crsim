//! A choice by team: the same-team action when the owner and its cause share a team, the enemy
//! action otherwise; a missing one schedules nothing.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::battle_action::ActionId;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "FilterByEnemy", rename_all = "camelCase")]
pub struct FilterByEnemy {
    pub same_team_action: Option<ActionId>,
    pub enemy_action: Option<ActionId>,
    pub row: ActionRow,
}

impl FilterByEnemy {
    pub fn new(
        row: ActionRow,
        same_team_action: Option<ActionId>,
        enemy_action: Option<ActionId>,
    ) -> Self {
        FilterByEnemy {
            same_team_action,
            enemy_action,
            row,
        }
    }

    /// (start(holder) :40 passes null).
    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        use crate::battle::action::{action_holder as ah, action_owner as ao};
        let Some(instigator) = instigator else {
            crate::refuse!("{} starts with no cause, not modelled", self.row.name);
        };
        let owner = ah::owner(w, holder).expect("an owned holder");
        let cause = ah::owner(w, instigator).expect("an owned holder");
        let same = ao::action_team(w, owner) == ao::action_team(w, cause);
        let chosen = if same { self.same_team_action } else { self.enemy_action };
        let chosen_name = chosen.map(|c| w.tree(me.tree).get(c).name().to_owned());
        ao::filtered_by_team(w, owner, &self.row.name, Some(cause), same, chosen_name.as_deref());
        if let Some(chosen) = chosen {
            ah::schedule_caused(w, holder, me.sibling(chosen), ah::OWN_DELAY, false, Some(holder));
        }
        None
    }
}
