//! An action that overrides its owner's projectile speed.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::functions::IntSupplier;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "OverrideProjectileSpeed",
    rename_all = "camelCase"
)]
pub struct OverrideProjectileSpeed {
    pub row: ActionRow,
    pub speed: Option<IntSupplier>,
}

impl OverrideProjectileSpeed {
    pub fn new(row: ActionRow, speed: Option<IntSupplier>) -> Self {
        OverrideProjectileSpeed { row, speed }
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
        let speed = match &self.speed {
            None => 0,
            Some(s) => s.get_as_int(w),
        };
        action_owner::override_projectile_speed(w, owner, &self.row.name, speed);
        None
    }
}
