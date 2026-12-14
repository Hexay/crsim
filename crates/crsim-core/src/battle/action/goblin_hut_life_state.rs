//! The Goblin Hut's life state, its starting action: waits for an enemy within reach and spawns a
//! goblin toward it at an interval; its run, Memory and the events the host logs.
//! Split: goblin_hut_life_state/run.rs holds the run.

mod run;

pub use run::GoblinHutLifeStateRun;

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder as ah;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner as ao;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::battle_action::ActionId;
use crate::battle::filter::game_object_filter::GameObjectFilter;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "GoblinHutLifeState$Columns", rename_all = "camelCase")]
pub struct Columns {
    pub spawn_interval_ms: i32,
    pub spawn_data: String,
    pub spawn_number: i32,
    pub spawn_offset: i32,
    pub single_deploy_offset_angle: i32,
    pub object_filter: Arc<GameObjectFilter>,
    pub on_spawn_action: Option<ActionId>,
    pub on_start_spawning_action: Option<ActionId>,
    pub on_start_waiting_action: Option<ActionId>,
    pub toggle_effect_tag: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "GoblinHutLifeState", rename_all = "camelCase")]
pub struct GoblinHutLifeState {
    pub columns: Columns,
    pub row: ActionRow,
}

impl GoblinHutLifeState {
    pub const NO_TARGET: i32 = -1;

    pub fn new(row: ActionRow, columns: Columns) -> Self {
        GoblinHutLifeState { columns, row }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = ah::owner(w, holder).expect("an owned holder");
        let host = ao::goblin_hut_life(w, owner);
        let mut run = GoblinHutLifeStateRun::new(host);
        run.action = me;
        run.columns = Some(self.columns.clone());
        run.begin(w);
        Some(ActionInstance::new(w, me, Run::GoblinHutLifeStateRun(Box::new(run))))
    }
}


/// `GoblinHutLifeState.Memory`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    pub timer_ms: i32,
    pub target: i32,
    pub lost: bool,
    pub count: i32,
}

/// `GoblinHutLifeState.Event` and its records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GoblinHutLifeStateEvent {
    Stepped {
        start: bool,
        /// None at the start.
        before: Option<Memory>,
        calls: Vec<String>,
        after: Memory,
    },
    Found {
        listed: Vec<i32>,
        found: i32,
    },
    SpawnPoint {
        count: i32,
        index: i32,
        target: i32,
        x: i32,
        y: i32,
        at_x: i32,
        at_y: i32,
    },
    TargetLeft {
        target: i32,
    },
}

