//! An attack chain: its resolver's parts, its count, the names of the actions it runs at each
//! stage, its phase buff, its longest duration and its gates. The run is unit/attack_chain_run.rs.

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::functions::IntSupplier;
use crate::battle::action::run_on_resolved_objects::ConeShape;
use crate::battle::filter::game_object_filter::GameObjectFilter;

pub const RANKED: i32 = 32;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "AttackChain$Columns",
    rename_all = "camelCase"
)]
pub struct AttackChainColumns {
    pub resolver: String,
    pub filter: Arc<GameObjectFilter>,
    pub cone: Option<ConeShape>,
    pub strategies: Vec<String>,
    pub chain_count: i32,
    pub reset_target_after_reach: bool,
    pub on_chain_began: Option<String>,
    pub on_reach_target: Option<String>,
    pub on_target_died: Option<String>,
    pub on_chain_complete: Option<String>,
    pub on_finished_action: Option<String>,
    pub chain_phase_buff: Option<String>,
    pub max_duration_ms: i32,
    pub chain_complete_if: Option<IntSupplier>,
    pub pause_if_attack_speed_zero: bool,
    pub stop_movement_when_at_target: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "AttackChain", rename_all = "camelCase")]
pub struct AttackChain {
    pub row: ActionRow,
    pub columns: AttackChainColumns,
}

impl AttackChain {
    pub fn new(row: ActionRow, columns: AttackChainColumns) -> Self {
        AttackChain { row, columns }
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
        ao::attack_chain(w, owner, me, holder)
    }
}
