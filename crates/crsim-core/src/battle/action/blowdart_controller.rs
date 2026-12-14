//! The evolved Dart Goblin's poison controller: a run on the object its darts hit that keeps a
//! stack and drops a poison area effect every SpawnInterval. The run is unit/blowdart_controller_run.rs.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "BlowdartController$Columns", rename_all = "camelCase")]
pub struct Columns {
    pub duration_ms: i32,
    pub crown_tower_duration_ms: i32,
    pub stack_amount_checks: Vec<i32>,
    pub max_stacks: i32,
    pub spawn_interval_ms: i32,
    pub aeo_list: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "BlowdartController", rename_all = "camelCase")]
pub struct BlowdartController {
    pub columns: Columns,
    pub row: ActionRow,
}

impl BlowdartController {
    pub fn new(row: ActionRow, columns: Columns) -> Self {
        BlowdartController { columns, row }
    }

    /// (start(holder) :76 passes null).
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
        ao::blowdart_controller(w, owner, me, instigator)
    }
}
