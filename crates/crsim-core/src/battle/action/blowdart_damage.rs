//! The evolved Dart Goblin's poison damage: the run a poison area's hit starts on the object it
//! reaches, which damages it every HitSpeed.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "BlowdartDamage$Columns", rename_all = "camelCase")]
pub struct Columns {
    /// The controller's row name.
    pub controller: String,
    pub duration_ms: i32,
    pub hit_speed_ms: i32,
    pub crown_tower_duration_ms: i32,
    pub crown_damage_multiplier: i32,
    pub damage_list: Vec<i32>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "BlowdartDamage", rename_all = "camelCase")]
pub struct BlowdartDamage {
    pub columns: Columns,
    pub row: ActionRow,
}

impl BlowdartDamage {
    pub fn new(row: ActionRow, columns: Columns) -> Self {
        BlowdartDamage { columns, row }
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
        let owner = ah::owner(w, holder).expect("an owned holder");
        ao::blowdart_damage(w, owner, me, instigator)
    }
}
