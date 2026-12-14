//! The hero Barbarian Barrel's reroll: a second rolling projectile from an offset after a delay.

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
    rename = "BarbBarrelHeroReRoll$Columns",
    rename_all = "camelCase"
)]
pub struct Columns {
    pub offset_y: i32,
    pub deploy_duration_ms: i32,
    pub spawn_delay_ms: i32,
    pub re_roll_projectile: String,
    pub rolling_tags: i64,
    pub on_re_roll_start_action: Option<ActionId>,
    pub on_re_roll_end_action: Option<ActionId>,
    pub on_deflected_action: Option<ActionId>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "BarbBarrelHeroReRoll",
    rename_all = "camelCase"
)]
pub struct BarbBarrelHeroReRoll {
    pub row: ActionRow,
    pub columns: Columns,
}

impl BarbBarrelHeroReRoll {
    pub fn new(row: ActionRow, columns: Columns) -> Self {
        BarbBarrelHeroReRoll { row, columns }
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
        ao::barb_barrel_re_roll(w, owner, me, phase)
    }
}
