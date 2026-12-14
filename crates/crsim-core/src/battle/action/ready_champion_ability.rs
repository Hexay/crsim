//! An action that readies its owner's champion ability.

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
#[serde(
    tag = "$class",
    rename = "ReadyChampionAbility",
    rename_all = "camelCase"
)]
pub struct ReadyChampionAbility {
    pub row: ActionRow,
    pub force_cooldown: bool,
}

impl ReadyChampionAbility {
    pub fn new(row: ActionRow, force_cooldown: bool) -> Self {
        ReadyChampionAbility {
            row,
            force_cooldown,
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
        let owner =
            action_holder::owner(w, holder).expect("ReadyChampionAbility runs on an owner");
        action_owner::ready_champion_ability(w, owner, me);
        None
    }
}
