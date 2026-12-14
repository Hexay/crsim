//! Makes a row of parallel projectiles across the line of the projectile it runs on.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "CreateParallelProjectiles", rename_all = "camelCase")]
pub struct CreateParallelProjectiles {
    pub projectile: Option<String>,
    pub count: i32,
    pub distance: i32,
    pub row: ActionRow,
}

impl CreateParallelProjectiles {
    pub fn new(row: ActionRow, projectile: Option<String>, count: i32, distance: i32) -> Self {
        CreateParallelProjectiles {
            projectile,
            count,
            distance,
            row,
        }
    }

    /// (start(holder) :58 passes no cause)
    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        use crate::battle::action::{action_holder as ah, action_owner as ao};
        if self.projectile.is_some() && self.count >= 1 {
            let owner = ah::owner(w, holder).expect("an owned holder");
            ao::shoot_projectiles_across(w, owner, me);
        }
        None
    }
}
