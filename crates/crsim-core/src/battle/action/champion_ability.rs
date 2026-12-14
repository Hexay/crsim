//! A champion's ability row; its run is its owner's.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "ChampionAbility", rename_all = "camelCase")]
pub struct ChampionAbility {
    pub row: ActionRow,
    pub allow_dynamic_reassignments: bool,
}

impl ChampionAbility {
    pub fn new(row: ActionRow, allow_dynamic_reassignments: bool) -> Self {
        ChampionAbility {
            row,
            allow_dynamic_reassignments,
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        use crate::battle::action::{action_holder as ah, action_owner as ao};
        let owner = ah::owner(w, holder).expect("an owned holder");
        ao::champion_ability(w, owner, me)
    }
}
