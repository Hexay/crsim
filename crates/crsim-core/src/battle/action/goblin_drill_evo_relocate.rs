//! The evolved Goblin Drill's relocation: it hides at hit point thresholds and reappears ahead.
//! The owner makes the run (`unit/goblin_drill_relocate_run.rs`).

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
    rename = "GoblinDrillEvoRelocate$Columns",
    rename_all = "camelCase"
)]
pub struct Columns {
    pub distance_based: bool,
    pub steps_to_move: i32,
    pub hide_time_ms: i32,
    pub hide_hp_thresholds: Vec<i32>,
    pub first_appear_action: Option<ActionId>,
    pub hide_actions: Vec<ActionId>,
    pub reappear_actions: Vec<ActionId>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "GoblinDrillEvoRelocate",
    rename_all = "camelCase"
)]
pub struct GoblinDrillEvoRelocate {
    pub row: ActionRow,
    pub columns: Columns,
}

impl GoblinDrillEvoRelocate {
    pub fn new(row: ActionRow, columns: Columns) -> Self {
        GoblinDrillEvoRelocate { row, columns }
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
        ao::goblin_drill_relocate(w, owner, me, holder)
    }
}
