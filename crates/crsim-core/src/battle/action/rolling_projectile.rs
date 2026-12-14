//! A rolling projectile that buffs what it rolls over.
//! The run (projectile/rolling_run.rs) is made by the owner.

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::filter::game_object_filter::GameObjectFilter;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "RollingProjectile$Columns",
    rename_all = "camelCase"
)]
pub struct Columns {
    pub speed: i32,
    pub distance_y: i32,
    pub distance_x: i32,
    pub radius: i32,
    pub buff_on_hit: String,
    pub buff_time_ms: i32,
    pub target_filter: Arc<GameObjectFilter>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "RollingProjectile", rename_all = "camelCase")]
pub struct RollingProjectile {
    pub row: ActionRow,
    pub columns: Columns,
}

impl RollingProjectile {
    pub fn new(row: ActionRow, columns: Columns) -> Self {
        RollingProjectile { row, columns }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder).expect("RollingProjectile runs on an owner");
        let phase = action_holder::holder_mut(w, holder).pass_phase;
        action_owner::rolling_projectile(w, owner, me, phase)
    }
}
