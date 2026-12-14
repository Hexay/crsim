//! The evolved Royal Ghost's run: the latch, the summon areas on the first hit and the damage
//! area's countdown. Host calls are `host_*` fns over the host's handle (the owner character);
//! `BattleEntity` references are EntityRefs.
//! Split: ghost_evo/summon.rs holds GhostEvo.Summon, its SummonRun and the SummonHost.

mod summon;

pub use summon::*;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_owner::{self, name_of};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, ActionId};
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity as ch;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

const STEP_MS: i32 = 50;

#[derive(Clone, Debug, Default, Serialize)]
#[serde(tag = "$class", rename = "GhostEvo$Columns", rename_all = "camelCase")]
pub struct GhostEvoColumns {
    pub summon_distance: i32,
    pub damage_area: Option<String>,
    pub damage_area_delay_ms: i32,
    pub left_area: Option<String>,
    pub right_area: Option<String>,
    pub summon: ActionId,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "GhostEvo", rename_all = "camelCase")]
pub struct GhostEvo {
    pub row: ActionRow,
    pub columns: GhostEvoColumns,
}

impl GhostEvo {
    pub fn new(row: ActionRow, columns: GhostEvoColumns) -> Self {
        GhostEvo { row, columns }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder).expect("a GhostEvo runs on an owner");
        let host = action_owner::ghost_evo_host(w, owner, me);
        let phase = action_holder::pass_phase(w, holder);
        host_started(w, host, me, phase);
        let run = GhostEvoRun::new(self, host);
        Some(ActionInstance::new(w, me, Run::GhostEvoRun(Box::new(run))))
    }
}

pub fn host_started(w: &mut BattleWorld, host: EntityRef, me: ActionRef, phase: i32) {
    ch::ghost_started(w, host, me, phase);
}

pub fn host_invisible(w: &BattleWorld, host: EntityRef) -> bool {
    ch::ghost_invisible(w, host)
}

pub fn host_reference(w: &BattleWorld, host: EntityRef) -> Option<EntityRef> {
    ch::ghost_reference(w, host)
}

pub fn host_x_of(w: &BattleWorld, host: EntityRef, entity: EntityRef) -> i32 {
    ch::ghost_x_of(w, host, entity)
}

pub fn host_y_of(w: &BattleWorld, host: EntityRef, entity: EntityRef) -> i32 {
    ch::ghost_y_of(w, host, entity)
}

pub fn host_x(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::ghost_x(w, host)
}

pub fn host_y(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::ghost_y(w, host)
}

/// The area's holder is its entity's handle.
pub fn host_make_area(
    w: &mut BattleWorld,
    host: EntityRef,
    row: Option<&str>,
    x: i32,
    y: i32,
    target: Option<EntityRef>,
) -> EntityRef {
    ch::ghost_make_area(w, host, row.expect("a GhostEvo area row"), x, y, target)
}

pub fn host_summoned(w: &mut BattleWorld, host: EntityRef, reference: EntityRef, x: i32, y: i32, countdown_ms: i32) {
    ch::ghost_summoned(w, host, Some(reference), x, y, countdown_ms);
}

/// `GhostEvo.Run`.
#[derive(Clone, Debug, Default)]
pub struct GhostEvoRun {
    pub host: EntityRef,
    pub columns: GhostEvoColumns,
    /// Starts true.
    pub latch: bool,
    pub reference: Option<EntityRef>,
    pub point_x: i32,
    pub point_y: i32,
    pub countdown_ms: i32,
}

impl GhostEvoRun {
    pub fn new(action: &GhostEvo, host: EntityRef) -> Self {
        GhostEvoRun { host, columns: action.columns.clone(), latch: true, ..Default::default() }
    }

    pub fn update(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {
        if self.countdown_ms >= 1 {
            self.countdown_ms -= STEP_MS;
            if self.countdown_ms == 0 && self.columns.damage_area.is_some() {
                let area = self.columns.damage_area.as_deref();
                host_make_area(w, self.host, area, self.point_x, self.point_y, self.reference);
            }
        }
        self.latch = host_invisible(w, self.host);
    }

    pub fn attack_ended(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if !self.latch {
            return;
        }
        self.reference = host_reference(w, self.host);
        let Some(reference) = self.reference else {
            let action = instance::action(w, holder, serial);
            crate::refuse!(
                "{} summons from a hit with no reference, whose point is not established",
                name_of(w, action)
            );
        };
        self.point_x = host_x_of(w, self.host, reference);
        self.point_y = host_y_of(w, self.host, reference);
        let dx = self.point_x - host_x(w, self.host);
        let dy = host_y(w, self.host) - self.point_y;
        let distance = fixed_math::isqrt(dx * dx + dy * dy);
        let a = fixed_math::div_or_zero(dy * self.columns.summon_distance, distance);
        let b = fixed_math::div_or_zero(dx * self.columns.summon_distance, distance);
        let action = instance::action(w, holder, serial);
        let summon_ref = action.sibling(self.columns.summon);
        let tree = w.tree(action.tree);
        let Action::GhostEvoSummon(summon) = tree.get(self.columns.summon) else {
            unreachable!("a GhostEvo's summon is a GhostEvo.Summon")
        };
        let (px, py) = (self.point_x, self.point_y);
        let left = host_make_area(w, self.host, self.columns.left_area.as_deref(), px - a, py - b, None);
        let left_owner = action_holder::owner(w, left).expect("an area's holder has an owner");
        let made = summon.run(w, summon_ref, left_owner, true, px, py, self.reference);
        action_holder::list(w, left, made);
        let right = host_make_area(w, self.host, self.columns.right_area.as_deref(), px + a, py + b, None);
        let right_owner = action_holder::owner(w, right).expect("an area's holder has an owner");
        let made = summon.run(w, summon_ref, right_owner, false, px, py, self.reference);
        action_holder::list(w, right, made);
        self.countdown_ms = self.columns.damage_area_delay_ms;
        host_summoned(w, self.host, reference, px, py, self.countdown_ms);
        if self.countdown_ms == 0 && self.columns.damage_area.is_some() {
            let area = self.columns.damage_area.as_deref();
            host_make_area(w, self.host, area, px, py, self.reference);
        }
    }

    pub fn object_left(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32, left_id: i32) {
        if let Some(reference) = self.reference
            && w.base_id(reference) == left_id
        {
            self.reference = None;
        }
    }
}
