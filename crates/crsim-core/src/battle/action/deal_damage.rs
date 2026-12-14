//! Damage dealt by the row's holder: an amount and its damage type.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::damage_type::DamageType;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "DealDamage", rename_all = "camelCase")]
pub struct DealDamage {
    pub row: ActionRow,
    pub base_damage_amount: i32,
    pub base_damage_type: Option<DamageType>,
}

impl DealDamage {
    pub fn new(
        row: ActionRow,
        base_damage_amount: i32,
        base_damage_type: Option<DamageType>,
    ) -> Self {
        DealDamage {
            row,
            base_damage_amount,
            base_damage_type,
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        use crate::battle::action::{action_holder as ah, action_owner as ao};
        if let Some(owner) = ah::owner(w, holder) {
            let source = instigator.and_then(|i| ah::owner(w, i));
            // Gotcha: a row without a damage type stops here rather than queueing a typeless hit.
            let kind = self.base_damage_type.as_ref().expect("a damage type");
            ao::queue_typed_hit(w, owner, source, self.base_damage_amount, kind, Some(me.tree));
        }
        None
    }
}
