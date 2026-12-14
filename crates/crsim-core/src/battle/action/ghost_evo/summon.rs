//! GhostEvo.Summon, the row its summon areas follow, the SummonRun each area lists and the
//! SummonHost (`summon_host_*` fns over the area's handle).

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::unit::area_effect_entity::AreaEffectGhostSummonHost;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

use super::STEP_MS;

/// (AreaEffectEntity:1603)
pub fn summon_host_spawn_summon(
    w: &mut BattleWorld,
    host: EntityRef,
    row: Option<&str>,
    reference: Option<EntityRef>,
    x: i32,
    y: i32,
) {
    let row = row.expect("a GhostEvo summon row");
    AreaEffectGhostSummonHost { w, me: host }.spawn_summon(row, reference, x, y);
}

/// `GhostEvo.SummonRun`: a summon area's countdown to its unit.
#[derive(Clone, Debug, Default)]
pub struct SummonRun {
    pub host: EntityRef,
    pub unit: Option<String>,
    pub point_x: i32,
    pub point_y: i32,
    pub reference: Option<EntityRef>,
    pub countdown_ms: i32,
}

impl SummonRun {
    pub fn new(
        action: &GhostEvoSummon,
        host: EntityRef,
        unit: Option<String>,
        x: i32,
        y: i32,
        reference: Option<EntityRef>,
    ) -> Self {
        SummonRun { host, unit, point_x: x, point_y: y, reference, countdown_ms: action.delay_ms }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        self.countdown_ms -= STEP_MS;
        if self.countdown_ms > 0 {
            return;
        }
        summon_host_spawn_summon(
            w,
            self.host,
            self.unit.as_deref(),
            self.reference,
            self.point_x,
            self.point_y,
        );
        instance::finish_base(w, holder, serial);
    }

    pub fn object_left(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32, left_id: i32) {
        if let Some(reference) = self.reference
            && w.base_id(reference) == left_id
        {
            self.reference = None;
        }
    }
}

/// `GhostEvo.Summon`.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "GhostEvo$Summon", rename_all = "camelCase")]
pub struct GhostEvoSummon {
    pub row: ActionRow,
    pub left_unit: Option<String>,
    pub right_unit: Option<String>,
    pub delay_ms: i32,
}

impl GhostEvoSummon {
    pub fn new(
        row: ActionRow,
        left_unit: Option<String>,
        right_unit: Option<String>,
        delay_ms: i32,
    ) -> Self {
        GhostEvoSummon {
            row,
            left_unit,
            right_unit,
            delay_ms,
        }
    }

    /// A copy whose summon runs wait `delay_ms`: a new action, not the built row.
    pub fn with_delay(&self, delay_ms: i32) -> Self {
        GhostEvoSummon::new(
            self.row.clone(),
            self.left_unit.clone(),
            self.right_unit.clone(),
            delay_ms,
        )
    }

    pub fn start(
        &self,
        _w: &mut BattleWorld,
        _me: ActionRef,
        _holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        crate::refuse!(
            "{} is scheduled as an action of its own, which is not modelled",
            self.row.name
        )
    }

    /// The summon run an area lists (`me` the Summon's ref, `area` the area's handle).
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        area: EntityRef,
        left: bool,
        x: i32,
        y: i32,
        reference: Option<EntityRef>,
    ) -> ActionInstance {
        let host = action_owner::ghost_summon_host(w, area);
        let unit = if left { self.left_unit.clone() } else { self.right_unit.clone() };
        let run = SummonRun::new(self, host, unit, x, y, reference);
        ActionInstance::new(w, me, Run::SummonRun(Box::new(run)))
    }
}
