//! A carried push: its owner pushes, and may damage, the objects around it.

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::filter::game_object_filter::GameObjectFilter;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "DamagingPushBack$Columns",
    rename_all = "camelCase"
)]
pub struct Columns {
    pub push_back_strength: i32,
    pub push_back_radius: i32,
    pub continuous_push_back: bool,
    pub distance_proportional_push: bool,
    pub push_back_damage: i32,
    pub no_counter: bool,
    pub push_to_side: bool,
    pub push_radius_directional_offset: i32,
    pub game_object_filter: Arc<GameObjectFilter>,
    pub push_filter: Arc<GameObjectFilter>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "DamagingPushBack", rename_all = "camelCase")]
pub struct DamagingPushBack {
    pub row: ActionRow,
    pub columns: Columns,
}

impl DamagingPushBack {
    pub fn new(row: ActionRow, columns: Columns) -> Self {
        DamagingPushBack { row, columns }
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
        ao::damaging_push_back(w, owner, me, phase)
    }
}
