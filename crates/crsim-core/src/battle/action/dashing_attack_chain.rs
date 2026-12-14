//! A dashing attack chain: its resolver's parts and its dash count. The run is
//! unit/dashing_attack_chain_run.rs.

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::run_on_resolved_objects::ConeShape;
use crate::battle::filter::game_object_filter::GameObjectFilter;

pub const RANKED: i32 = 32;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "DashingAttackChain$Columns",
    rename_all = "camelCase"
)]
pub struct DashingAttackChainColumns {
    pub resolver: String,
    pub filter: Arc<GameObjectFilter>,
    pub cone: Option<ConeShape>,
    pub strategies: Vec<String>,
    pub dash_count: i32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "DashingAttackChain",
    rename_all = "camelCase"
)]
pub struct DashingAttackChain {
    pub row: ActionRow,
    pub columns: DashingAttackChainColumns,
}

impl DashingAttackChain {
    pub fn new(row: ActionRow, columns: DashingAttackChainColumns) -> Self {
        DashingAttackChain { row, columns }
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
        ao::dashing_attack_chain(w, owner, me, holder)
    }
}
