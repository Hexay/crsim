//! An action that sets its owner's shield to a percent of its maximum.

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
#[serde(tag = "$class", rename = "SetShield", rename_all = "camelCase")]
pub struct SetShield {
    pub row: ActionRow,
    pub shield_percent: i32,
}

impl SetShield {
    pub fn new(row: ActionRow, shield_percent: i32) -> Self {
        SetShield {
            row,
            shield_percent,
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder)?;
        // The shield maximum, read first: below 1 nothing at all is written.
        let hp = action_owner::action_hit_points_mut(w, owner)?;
        let shield_maximum = hp.shield_maximum;
        if shield_maximum < 1 {
            return None;
        }
        let percent = self.shield_percent.clamp(0, 100);
        hp.shield = percent * shield_maximum / 100;
        None
    }
}
