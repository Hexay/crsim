//! A barrage: one area effect per bomb, each at its offsets across the arena.
//! The run is unit/cannon_barrage_run.rs.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "CannonBarrage", rename_all = "camelCase")]
pub struct CannonBarrage {
    pub row: ActionRow,
    pub vertical_offsets: Vec<i32>,
    pub absolute_horizontal_offsets: Vec<i32>,
    pub area_effects: Vec<String>,
}

impl CannonBarrage {
    pub fn new(
        row: ActionRow,
        vertical_offsets: Vec<i32>,
        absolute_horizontal_offsets: Vec<i32>,
        area_effects: Vec<String>,
    ) -> Self {
        CannonBarrage {
            row,
            vertical_offsets,
            absolute_horizontal_offsets,
            area_effects,
        }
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
        ao::cannon_barrage(w, owner, me, phase)
    }
}
