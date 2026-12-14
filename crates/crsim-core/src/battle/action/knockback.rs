//! A knock into the air: its height, its duration, its landing action and whether that takes the
//! knock's cause. The run is unit/knockback_run.rs.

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
#[serde(tag = "$class", rename = "Knockback", rename_all = "camelCase")]
pub struct Knockback {
    pub row: ActionRow,
    pub height: i32,
    pub duration_ms: i32,
    pub landing_action: Option<String>,
    pub pass_instigator: bool,
}

impl Knockback {
    pub fn new(
        row: ActionRow,
        height: i32,
        duration_ms: i32,
        landing_action: Option<String>,
        pass_instigator: bool,
    ) -> Self {
        Knockback {
            row,
            height,
            duration_ms,
            landing_action,
            pass_instigator,
        }
    }

    pub fn plain(row: ActionRow, height: i32, duration_ms: i32) -> Self {
        Knockback::new(row, height, duration_ms, None, false)
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder).expect("Knockback runs on an owner");
        let phase = action_holder::holder_mut(w, holder).pass_phase;
        let cause = instigator.and_then(|i| action_holder::owner(w, i));
        action_owner::knockback(w, owner, me, phase, cause)
    }
}
