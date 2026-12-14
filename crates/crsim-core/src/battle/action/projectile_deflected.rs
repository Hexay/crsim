//! A projectile's own deflection, the action a row's CustomDeflectAction names.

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
#[serde(tag = "$class", rename = "ProjectileDeflected", rename_all = "camelCase")]
pub struct ProjectileDeflected {
    pub row: ActionRow,
}

impl ProjectileDeflected {
    pub fn new(row: ActionRow) -> Self {
        ProjectileDeflected { row }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder).expect("ProjectileDeflected runs on an owner");
        let cause = instigator.and_then(|i| action_holder::owner(w, i));
        action_owner::projectile_deflected(w, owner, me, cause);
        None
    }
}
