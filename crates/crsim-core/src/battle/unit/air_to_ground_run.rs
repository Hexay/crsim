//! An air-to-ground hold's run on its unit: the descent, the hold, the climb back and the pushes
//! each step makes, and the re-trigger that restarts it.

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::finish_base;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::air_to_ground::AirToGround;
use crate::battle::action::battle_action::Action;
use crate::battle::data::client_17_456;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;

const STEP_MS: i32 = 50;

pub const GROUND: i32 = 0;
pub const DESCENDING: i32 = 1;
pub const HELD: i32 = 2;
pub const CLIMBING: i32 = 3;

#[derive(Clone, Debug, Default)]
pub struct AirToGroundRun {
    /// The AirToGround action.
    pub row: ActionRef,
    pub unit: EntityRef,
    /// -1 until measured (`new` sets it).
    pub height: i32,
    pub hovering: bool,
    /// -1 until counted.
    pub counter: i32,
    pub phase: i32,
}

fn row_of(w: &BattleWorld, row: ActionRef) -> AirToGround {
    let tree = w.tree(row.tree);
    let Action::AirToGround(a) = tree.get(tree.resolve(row.id)) else {
        panic!("an AirToGround action");
    };
    a.clone()
}

fn finished(w: &BattleWorld, holder: EntityRef, serial: u32) -> bool {
    action_holder::holder(w, holder)
        .and_then(|h| h.instance(serial))
        .is_some_and(|i| i.finished)
}

impl AirToGroundRun {
    pub fn new(w: &mut BattleWorld, row: ActionRef, unit: EntityRef) -> Self {
        let a = row_of(w, row);
        let mut run =
            AirToGroundRun { row, unit, height: -1, hovering: false, counter: -1, phase: GROUND };
        let e = w.we(unit);
        let flying = if e.flying_height_override > 0 {
            e.flying_height_override
        } else {
            e.data.flying_height
        };
        if flying >= 1 {
            run.height = flying;
            if w.we(unit).view.air {
                run.phase = DESCENDING;
                run.counter = a.transition_duration_ms;
            } else {
                run.phase = HELD;
                run.counter = a.total_duration_ms - a.transition_duration_ms;
            }
        } else if world_entity::layer_hovering(w, unit) {
            run.hovering = true;
            run.phase = HELD;
            run.counter = a.total_duration_ms;
        } else {
            run.phase = GROUND;
            run.counter = a.total_duration_ms;
        }
        run
    }

    pub fn new_from(
        w: &mut BattleWorld,
        row: ActionRef,
        unit: EntityRef,
        from: &AirToGroundRun,
    ) -> Self {
        AirToGroundRun {
            row,
            unit,
            height: w.we(unit).data.flying_height,
            hovering: false,
            counter: from.counter,
            phase: from.phase,
        }
    }

    pub fn starts_on_the_ground(&self) -> bool {
        self.phase != DESCENDING
    }

    pub fn phase(&self) -> i32 {
        self.phase
    }

    pub fn counter(&self) -> i32 {
        self.counter
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let a = row_of(w, self.row);
        let phase_before = self.phase;
        let counter_before = self.counter;
        let mut pushes = Vec::new();
        match self.phase {
            GROUND => {
                if self.counter <= 0 {
                    self.end(w, holder, serial);
                } else {
                    // libg 0x12cd9bc: a hold begun on the ground keeps a later lift down.
                    let lifted = if client_17_456::plays(w.records().tables().version()) {
                        w.we(self.unit).flying_height_override
                    } else {
                        0
                    };
                    self.push(w, -lifted, &mut pushes);
                    if a.allow_is_ground_tag_on_idle {
                        world_entity::raise_force_is_ground(w, self.unit);
                    }
                    self.counter -= STEP_MS;
                }
            }
            DESCENDING => self.descend(w, holder, serial, &mut pushes),
            HELD => self.hold(w, holder, serial, &mut pushes),
            CLIMBING => {
                let t = a.transition_duration_ms;
                let now = if self.counter < 0 {
                    self.height
                } else if self.counter > t {
                    0
                } else {
                    self.height + -self.height * self.counter / t
                };
                self.push(w, now - self.height, &mut pushes);
                if self.counter <= 0 {
                    self.end(w, holder, serial);
                } else {
                    self.counter -= STEP_MS;
                }
            }
            _ => panic!("phase {}", self.phase),
        }
        let done = finished(w, holder, serial);
        if self.phase != phase_before || done {
            let id = w.base_id(self.unit);
            w.events.air_to_ground_stepped(
                w.tick,
                id,
                phase_before,
                self.phase,
                counter_before,
                self.counter,
                done,
                &pushes,
            );
        }
    }

    fn descend(&mut self, w: &mut BattleWorld, holder: EntityRef, _serial: u32, pushes: &mut Vec<i32>) {
        let a = row_of(w, self.row);
        let t = a.transition_duration_ms;
        let now = if self.counter < 0 {
            0
        } else if self.counter > t {
            self.height
        } else {
            self.counter * self.height / t
        };
        self.push(w, now - self.height, pushes);
        if self.counter > 0 {
            self.counter -= STEP_MS;
            return;
        }
        self.phase = HELD;
        self.counter = a.total_duration_ms - 2 * t;
        if let Some(on_ground) = a.on_ground
            && landing_actions_run(w, self.row, self.unit)
        {
            action_holder::schedule_caused(
                w,
                holder,
                self.row.sibling(on_ground),
                OWN_DELAY,
                false,
                Some(holder),
            );
        }
    }

    fn hold(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, pushes: &mut Vec<i32>) {
        world_entity::raise_force_is_ground(w, self.unit);
        self.push(w, -self.height, pushes);
        if self.counter > 0 {
            self.counter -= STEP_MS;
            return;
        }
        if self.hovering {
            self.end(w, holder, serial);
            return;
        }
        self.phase = CLIMBING;
        self.counter = row_of(w, self.row).transition_duration_ms - STEP_MS;
    }

    fn push(&mut self, w: &mut BattleWorld, delta: i32, pushes: &mut Vec<i32>) {
        if w.we(self.unit).has_movement_component() {
            w.we_mut(self.unit).push_height(delta, 0);
            pushes.push(delta);
        }
    }

    fn end(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        finish_base(w, holder, serial);
        let a = row_of(w, self.row);
        // A jump keeps its landing waypoint, even under a taunt.
        let jumping = w.we(self.unit).view.state == grid_entity_state::JUMPING;
        if a.reset_path_at_end && self.height >= 1 && !jumping && w.we(self.unit).has_movement_component() {
            if w.as_ch(self.unit).is_none() {
                crate::refuse!(
                    "{} ends on {}, not a character, resetting its path, which is not modelled",
                    a.row.name,
                    w.we(self.unit).name()
                );
            }
            w.ch_mut(self.unit).reset_route();
        }
    }

    pub fn retrigger(
        &mut self,
        w: &mut BattleWorld,
        _holder: EntityRef,
        _serial: u32,
        _instigator: Option<EntityRef>,
    ) {
        let a = row_of(w, self.row);
        match self.phase {
            GROUND => self.counter = a.total_duration_ms,
            HELD => self.counter = a.total_duration_ms - a.transition_duration_ms,
            CLIMBING => {
                self.counter = a.transition_duration_ms - self.counter;
                self.phase = DESCENDING;
            }
            _ => {}
        }
        let id = w.base_id(self.unit);
        w.events.air_to_ground_retriggered(w.tick, id, &a.row.name, self.phase, self.counter);
    }
}

pub fn landing_actions_run(w: &mut BattleWorld, row: ActionRef, unit: EntityRef) -> bool {
    if !w.as_ch(unit).is_some_and(|c| c.clone) {
        return true;
    }
    let a = row_of(w, row);
    if a.clone_triggers_landing_actions {
        crate::refuse!(
            "{} schedules its action once on the ground on the clone {}, whose row sets CloneTriggersLandingActions, which is not modelled",
            a.row.name,
            w.we(unit).name()
        );
    }
    false
}
