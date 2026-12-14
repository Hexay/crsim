//! The evolved Executioner's axe controller: its two damages, its strong range, its push and its
//! strong hit's action.
//! The run is projectile/executioner_run.rs.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::battle_action::ActionId;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "ExecutionerEvoProjectile",
    rename_all = "camelCase"
)]
pub struct ExecutionerEvoProjectile {
    pub row: ActionRow,
    pub damage: i32,
    pub strong_damage: i32,
    pub strong_damage_range: i32,
    pub first_strong_hit_pushback: i32,
    pub strong_hit_action: Option<ActionId>,
}

impl ExecutionerEvoProjectile {
    pub fn new(
        row: ActionRow,
        damage: i32,
        strong_damage: i32,
        strong_damage_range: i32,
        first_strong_hit_pushback: i32,
        strong_hit_action: Option<ActionId>,
    ) -> Self {
        ExecutionerEvoProjectile {
            row,
            damage,
            strong_damage,
            strong_damage_range,
            first_strong_hit_pushback,
            strong_hit_action,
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
        let phase = ah::holder_mut(w, holder).pass_phase;
        ao::executioner_controller(w, owner, me, phase)
    }
}
