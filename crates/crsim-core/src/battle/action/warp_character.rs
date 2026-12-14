//! A warp: its offset, landing avoidance and resets, and for an InjectedCharacter warp its
//! flight. The run (unit/warp_run.rs) is made by the owner.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::functions::IntSupplier;
use crate::battle::action::action_run::Run;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::warp_run::WarpRun;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "WarpCharacter$Columns",
    rename_all = "camelCase"
)]
pub struct WarpCharacterColumns {
    pub warp_x: i32,
    pub warp_y: i32,
    pub reset_path: bool,
    pub reset_target: bool,
    pub avoid_water: bool,
    pub avoid_blocked: bool,
    pub reset_pending_damage: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "WarpCharacter$Flight",
    rename_all = "camelCase"
)]
pub struct WarpCharacterFlight {
    pub speed_per_step: i32,
    pub acceleration: i32,
    pub offset_x: i32,
    pub offset_y: i32,
    pub force_keep_target: bool,
    pub on_warp_end: Option<String>,
}

/// An AbsoluteWarp's destination expressions (17.456); an absent one falls back to WarpX/WarpY.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "WarpCharacter$Absolute", rename_all = "camelCase")]
pub struct AbsolutePoint {
    pub x: Option<IntSupplier>,
    pub y: Option<IntSupplier>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "WarpCharacter", rename_all = "camelCase")]
pub struct WarpCharacter {
    pub row: ActionRow,
    pub columns: WarpCharacterColumns,
    pub flight: Option<WarpCharacterFlight>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub absolute: Option<AbsolutePoint>,
}

impl WarpCharacter {
    pub fn new(
        row: ActionRow,
        columns: WarpCharacterColumns,
        flight: Option<WarpCharacterFlight>,
    ) -> Self {
        WarpCharacter {
            row,
            columns,
            flight,
            absolute: None,
        }
    }

    pub fn with_absolute(mut self, point: AbsolutePoint) -> Self {
        self.absolute = Some(point);
        self
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        if let Some(point) = &self.absolute {
            let area = action_holder::owner(w, holder).filter(|&o| w.as_aoe(o).is_some());
            let Some(area) = area else {
                crate::refuse!("{} warps a holder other than an area effect to a point, not modelled", self.row.name);
            };
            let x = point.x.as_ref().map_or(self.columns.warp_x, |e| e.get_as_int(w));
            let y = point.y.as_ref().map_or(self.columns.warp_y, |e| e.get_as_int(w));
            let run = WarpRun::to_point(w, me, area, x, y);
            return Some(ActionInstance::new(w, me, Run::WarpRun(Box::new(run))));
        }
        if self.flight.is_some() {
            crate::refuse!(
                "{} is started as a flying warp with no injected target, not modelled",
                self.row.name
            );
        }
        let owner = action_holder::owner(w, holder).expect("WarpCharacter runs on an owner");
        let phase = action_holder::holder_mut(w, holder).pass_phase;
        action_owner::warp(w, owner, me, phase);
        None
    }
}
