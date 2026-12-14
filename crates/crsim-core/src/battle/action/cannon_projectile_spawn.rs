//! A bomb drop: its projectile and the height it falls from.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "CannonProjectileSpawn",
    rename_all = "camelCase"
)]
pub struct CannonProjectileSpawn {
    pub row: ActionRow,
    pub projectile: String,
    pub height: i32,
}

impl CannonProjectileSpawn {
    pub fn new(row: ActionRow, projectile: String, height: i32) -> Self {
        CannonProjectileSpawn {
            row,
            projectile,
            height,
        }
    }

    /// (start(holder) :51 passes null).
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
            crate::refuse!("{} runs without a cause, not modelled", self.row.name);
        };
        let cause = ah::owner(w, instigator).expect("an owned holder");
        let phase = ah::holder_mut(w, holder).pass_phase;
        ao::cannon_bomb(w, cause, me, phase);
        None
    }
}
