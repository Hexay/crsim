//! A push of a character away from its cause, due a fixed tick after the start: the push, the
//! success and failure schedules, the cause's leave and the run let go before its push.

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance;
use crate::battle::action::action_owner::{self, name_of};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::action::do_pushback_from_instigator::DoPushbackFromInstigator;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Default)]
pub struct PushbackFromInstigatorRun {
    /// The DoPushbackFromInstigator action.
    pub row: ActionRef,
    /// The CharacterEntity the run is on.
    pub unit: EntityRef,
    /// The WorldEntity that caused it.
    pub instigator: EntityRef,
    pub due: i32,
    pub cause_x: i32,
    pub cause_gone: bool,
}

fn action(w: &BattleWorld, row: ActionRef) -> DoPushbackFromInstigator {
    match w.tree(row.tree).get(row.id) {
        Action::DoPushbackFromInstigator(a) => a.clone(),
        _ => unreachable!("a PushbackFromInstigatorRun's action is a DoPushbackFromInstigator"),
    }
}

impl PushbackFromInstigatorRun {
    pub fn new(
        w: &mut BattleWorld,
        row: ActionRef,
        unit: EntityRef,
        instigator: EntityRef,
        cause_x: i32,
    ) -> Self {
        let due = action(w, row).due_tick(w.tick);
        PushbackFromInstigatorRun { row, unit, instigator, due, cause_x, cause_gone: false }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if w.tick != self.due {
            return;
        }
        self.push(w);
        action_instance::finish_base(w, holder, serial);
    }

    pub fn push(&mut self, w: &mut BattleWorld) {
        let row = action(w, self.row);
        let c = &row.columns;
        if !self.cause_gone && !action_owner::action_alive(w, self.instigator) {
            crate::refuse!(
                "{} pushes after its cause {} died, not modelled",
                name_of(w, self.row),
                w.we(self.instigator).name()
            );
        }
        let mut pushed = false;
        let unit = w.ch(self.unit);
        if unit.entity.has_movement_component() && (unit.entity.view.flags & c.disallow_tags) == 0 {
            // The point lies on the owner's line along the length, the offset beside it toward the
            // side of the arena's centre line the cause stands on.
            let centre = w.tile_map.width() * 250;
            // A cause that has left gives the point it is kept with, where it stood as the push was
            // scheduled.
            let from = if self.cause_gone { self.cause_x } else { w.we(self.instigator).view.x };
            let x = unit.entity.view.x + (if centre > from { -1 } else { 1 }) * c.directional_offset;
            let y = unit.entity.view.y;
            pushed = character_entity::pushed_from_instigator(w, self.unit, x, y, c) == 1;
        }
        // The schedules on the cause need it in the battle; the success action on the unit goes with
        // the cause, kept when it has left.
        if pushed {
            if !self.cause_gone {
                self.schedule(w, self.instigator, self.unit, c.success_on_instigator.as_deref());
            }
            self.schedule(w, self.unit, self.instigator, c.success_action.as_deref());
            if c.reset_avoidance {
                w.ch_mut(self.unit).unit.as_mut().expect("a unit with a movement component").movement.avoidance_blend = 0;
            }
        } else if !self.cause_gone {
            self.schedule(w, self.instigator, self.unit, c.failure_on_instigator.as_deref());
        }
    }

    pub fn schedule(
        &self,
        w: &mut BattleWorld,
        target: EntityRef,
        cause: EntityRef,
        name: Option<&str>,
    ) {
        let Some(name) = name else {
            return;
        };
        let built = world_entity::build_action(w, target, name);
        let target_holder = world_entity::action_holder(w, target);
        let cause_holder = world_entity::action_holder(w, cause);
        action_holder::schedule_caused(w, target_holder, built, OWN_DELAY, false, Some(cause_holder));
    }

    pub fn object_left(
        &mut self,
        w: &mut BattleWorld,
        holder: EntityRef,
        serial: u32,
        left_id: i32,
    ) {
        if !action_instance::listed(w, holder, serial).finished && left_id == w.base_id(self.instigator) {
            // The cause is kept with its side and the point it stood on as the push was scheduled,
            // wherever it has moved since.
            self.cause_gone = true;
        }
    }

    pub fn stop(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {
        if w.tick >= self.due {
            return;
        }
        if self.cause_gone || w.live_or_queued(w.base_id(self.instigator)) != Some(self.instigator) {
            // The cause left in an earlier removal (kept as gone) or leaves in this one (no longer
            // listed): the failure action has no object to run on.
            return;
        }
        if !action_owner::action_alive(w, self.instigator) {
            crate::refuse!(
                "{} on {} was let go before its push with its cause {} dead but still listed, not modelled",
                name_of(w, self.row),
                w.ch(self.unit).entity.name(),
                w.we(self.instigator).name()
            );
        }
        let failure = action(w, self.row).columns.failure_on_instigator;
        self.schedule(w, self.instigator, self.instigator, failure.as_deref());
    }
}
