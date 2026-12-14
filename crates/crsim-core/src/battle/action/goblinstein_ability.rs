//! Goblinstein's tether ability row; its run is its owner's (unit::goblinstein_run).

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::filter::game_object_filter::GameObjectFilter;

/// `GoblinsteinAbility.Columns`: the ability row's own columns.
#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "GoblinsteinAbility$Columns",
    rename_all = "camelCase"
)]
pub struct GoblinsteinAbilityColumns {
    pub tether_duration_ms: i32,
    pub death_area_effect: Option<String>,
    pub tether_width: i32,
    pub tether_damage: i32,
    pub tether_crown_tower_damage: i32,
    pub tether_hit_interval_ms: i32,
    pub tether_hit_action_interval_ms: i32,
    pub tether_damage_targets: Option<Arc<GameObjectFilter>>,
    pub tether_hit_action: Option<String>,
    pub on_tether_activation_action: Option<String>,
    pub on_tether_activation_action_on_connected_unit: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "GoblinsteinAbility",
    rename_all = "camelCase"
)]
pub struct GoblinsteinAbility {
    pub row: ActionRow,
    pub columns: GoblinsteinAbilityColumns,
}

impl GoblinsteinAbility {
    pub fn new(row: ActionRow, columns: GoblinsteinAbilityColumns) -> Self {
        GoblinsteinAbility { row, columns }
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
        ao::goblinstein_ability(w, owner, me, phase)
    }
}
