//! A push of the owner away from its cause after a delay, and the actions on success or failure.
//! The owner makes the run (`unit/pushback_from_instigator_run.rs`).

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::spawn::spawn_host;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math::isqrt;

const STEP_MS: i32 = 50;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "DoPushbackFromInstigator$Columns",
    rename_all = "camelCase"
)]
pub struct Columns {
    pub delay_ms: i32,
    /// DirectionMode FromInstigator with no delay: pushed at once along the cause's line (see `push_now`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub from_instigator: bool,
    pub strength: i32,
    pub directional_offset: i32,
    pub disallow_tags: i64,
    pub forced: bool,
    pub attack: bool,
    pub proportional: bool,
    pub reset_if_stronger: bool,
    pub invisible: bool,
    pub reset_avoidance: bool,
    pub success_on_instigator: Option<String>,
    pub failure_on_instigator: Option<String>,
    pub success_action: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "DoPushbackFromInstigator",
    rename_all = "camelCase"
)]
pub struct DoPushbackFromInstigator {
    pub row: ActionRow,
    pub columns: Columns,
}

impl DoPushbackFromInstigator {
    pub fn new(row: ActionRow, columns: Columns) -> Self {
        DoPushbackFromInstigator { row, columns }
    }

    pub fn due_tick(&self, start_tick: i32) -> i32 {
        start_tick + self.columns.delay_ms / STEP_MS
    }

    /// (start(holder) :111 passes no cause)
    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        use crate::battle::action::{action_holder as ah, action_owner as ao};
        let Some(instigator) = instigator else {
            crate::refuse!("{} runs with no cause, not modelled", self.row.name);
        };
        let owner = ah::owner(w, holder).expect("an owned holder");
        if self.columns.from_instigator {
            let Some(cause) = ah::owner(w, instigator) else {
                crate::refuse!("{} runs with a cause that owns nothing, not modelled", self.row.name);
            };
            self.push_now(w, owner, cause);
            return None;
        }
        let (phase, cause_x) = {
            let h = ah::holder_mut(w, holder);
            (h.pass_phase, h.starting_cause_x)
        };
        let cause = ah::owner(w, instigator);
        ao::pushback_from_instigator(w, owner, me, phase, cause, cause_x)
    }

    /// libg 0x119e104 mode 0: toward the unit's point `directional_offset` along the unit-to-cause line (a
    /// negative offset pushes away); no movement or a disallowed tag pushes nothing.
    fn push_now(&self, w: &mut BattleWorld, unit: EntityRef, cause: EntityRef) {
        let Some(character) = w.as_ch(unit) else { return };
        let c = &self.columns;
        if !character.entity.has_movement_component() || (character.entity.view.flags & c.disallow_tags) != 0 {
            return;
        }
        let (ux, uy) = (character.entity.view.x, character.entity.view.y);
        let (dx, dy) = (spawn_host::x(w, cause) - ux, spawn_host::y(w, cause) - uy);
        let length = isqrt(dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))).max(1);
        let (x, y) = (ux + c.directional_offset * dx / length, uy + c.directional_offset * dy / length);
        if character_entity::pushed_from_instigator(w, unit, x, y, c) == 1 && c.reset_avoidance {
            w.ch_mut(unit).unit.as_mut().expect("a unit with a movement component").movement.avoidance_blend = 0;
        }
    }
}
