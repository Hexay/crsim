//! Damage the row's holder takes: its inline damage and an added amount.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::functions::IntSupplier;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

pub const NO_TOWER_DAMAGE: i32 = -1;

/// `TakeDamage.Damage`.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "TakeDamage$Damage", rename_all = "camelCase")]
pub struct Damage {
    pub base_damage: i32,
    pub tower_damage: i32,
    pub reflected: bool,
    pub no_protection: bool,
    pub no_amplification: bool,
    pub level_scaled: bool,
    pub damages_hidden: bool,
}

impl Damage {
    pub fn amount(&self, crown_tower: bool) -> i32 {
        if crown_tower && self.tower_damage >= 0 {
            self.tower_damage
        } else {
            self.base_damage
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "TakeDamage", rename_all = "camelCase")]
pub struct TakeDamage {
    pub row: ActionRow,
    pub damage: Damage,
    pub added_damage: Option<IntSupplier>,
}

impl TakeDamage {
    pub fn new(row: ActionRow, damage: Damage, added_damage: Option<IntSupplier>) -> Self {
        TakeDamage {
            row,
            damage,
            added_damage,
        }
    }

    /// :110 (start(ActionHolder) :105 passes none)
    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder)?;
        action_owner::action_hit_points(w, owner)?;
        let added = match &self.added_damage {
            None => 0,
            Some(a) => a.get_as_int(w),
        };
        let source = instigator.and_then(|i| action_holder::owner(w, i));
        action_owner::queue_action_damage(w, owner, source, &self.damage, added);
        None
    }
}
