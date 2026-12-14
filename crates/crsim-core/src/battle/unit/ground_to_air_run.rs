//! A ground-to-air lift's run on its character: the climb, the hold, the descent and the landing,
//! with the pushes each step makes.

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::finish_base;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::{Action, ActionId};
use crate::battle::action::ground_to_air::GroundToAir;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid::relocation;
use crate::pathfinding::grid_entities::EntityRef;

const STEP_MS: i32 = 50;

pub const CLIMBING: i32 = 1;
pub const HELD: i32 = 2;
pub const DESCENDING: i32 = 3;

const AIR_WHILE_ABOVE_MS: i32 = 149;

#[derive(Clone, Debug, Default)]
pub struct GroundToAirRun {
    /// The GroundToAir action.
    pub row: ActionRef,
    pub unit: EntityRef,
    pub row_height: i32,
    pub counter: i32,
    pub phase: i32,
}

fn row_of(w: &BattleWorld, row: ActionRef) -> GroundToAir {
    let tree = w.tree(row.tree);
    let Action::GroundToAir(g) = tree.get(tree.resolve(row.id)) else {
        panic!("a GroundToAir action");
    };
    g.clone()
}

/// `holder.schedule(action, OWN_DELAY, false, holder)`.
fn schedule_own(w: &mut BattleWorld, holder: EntityRef, row: ActionRef, action: Option<ActionId>) {
    if let Some(action) = action {
        action_holder::schedule_caused(w, holder, row.sibling(action), OWN_DELAY, false, Some(holder));
    }
}

impl GroundToAirRun {
    pub fn new(w: &mut BattleWorld, row: ActionRef, unit: EntityRef) -> Self {
        let g = row_of(w, row);
        w.we_mut(unit).flying_height_override = g.flying_height;
        let row_height = w.we(unit).data.flying_height;
        let mut run = GroundToAirRun { row, unit, row_height, counter: 0, phase: CLIMBING };
        let t = g.transition_duration_ms;
        if !world_entity::layer_air(w, unit) {
            run.counter = t;
            return run;
        }
        let view = &w.we(unit).view;
        let height = view.z + view.height_offset;
        let flying = g.flying_height;
        if height >= flying {
            if row_height >= 1 {
                crate::refuse!(
                    "{} lifts {}, a flying row already in the air at its flying height, which is not modelled",
                    g.row.name,
                    w.we(unit).name()
                );
            }
            run.phase = HELD;
            run.counter = g.total_duration_ms - t;
            return run;
        }
        run.counter = t - if flying > height { divide(t * height, flying) } else { t };
        run
    }

    pub fn phase(&self) -> i32 {
        self.phase
    }

    pub fn counter(&self) -> i32 {
        self.counter
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let phase_before = self.phase;
        let counter_before = self.counter;
        let mut pushes = Vec::new();
        match self.phase {
            CLIMBING => self.climb(w, holder, serial, &mut pushes),
            HELD => self.hold(w, holder, serial, &mut pushes),
            DESCENDING => self.descend(w, holder, serial, &mut pushes),
            _ => panic!("phase {}", self.phase),
        }
        let id = w.base_id(self.unit);
        w.events.ground_to_air_stepped(
            w.tick,
            id,
            phase_before,
            self.phase,
            counter_before,
            self.counter,
            &pushes,
        );
    }

    fn climb(&mut self, w: &mut BattleWorld, holder: EntityRef, _serial: u32, pushes: &mut Vec<i32>) {
        let g = row_of(w, self.row);
        let tags = w.force_is_air() | g.to_air_tags;
        w.we_mut(self.unit).raise_watched(tags);
        let t = g.transition_duration_ms;
        let height = g.flying_height;
        let now = if self.counter < 0 {
            height
        } else if self.counter > t {
            0
        } else {
            divide(-(height * self.counter), t) + height
        };
        let moving = character_entity::movement_on(w, self.unit);
        if moving {
            w.we_mut(self.unit).push_height(now - self.row_height, height);
            pushes.push(now - self.row_height);
        }
        if self.counter > 0 {
            self.counter -= STEP_MS;
            return;
        }
        self.phase = HELD;
        if moving && g.reset_path_in_air {
            w.ch_mut(self.unit).reset_route();
        }
        self.counter = g.total_duration_ms - 2 * t;
        schedule_own(w, holder, self.row, g.on_fly_height_reached);
    }

    fn hold(&mut self, w: &mut BattleWorld, holder: EntityRef, _serial: u32, pushes: &mut Vec<i32>) {
        let g = row_of(w, self.row);
        let tags = w.force_is_air() | g.on_air_tags;
        w.we_mut(self.unit).raise_watched(tags);
        if w.we(self.unit).has_movement_component() {
            w.we_mut(self.unit).push_height(g.flying_height, g.flying_height);
            pushes.push(g.flying_height);
        }
        if self.counter <= 0 {
            self.phase = DESCENDING;
            self.counter = g.transition_duration_ms;
            schedule_own(w, holder, self.row, g.on_start_descending);
        }
        self.counter -= STEP_MS;
    }

    fn descend(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, pushes: &mut Vec<i32>) {
        let g = row_of(w, self.row);
        let mut tags = g.to_ground_tags;
        if self.counter > AIR_WHILE_ABOVE_MS {
            tags |= w.force_is_air();
        }
        w.we_mut(self.unit).raise_watched(tags);
        let t = g.transition_duration_ms;
        let height = g.flying_height;
        if w.we(self.unit).has_movement_component() {
            let now = if self.counter < 0 {
                self.row_height
            } else if self.counter > t {
                height
            } else {
                divide((height - self.row_height) * self.counter, t) + self.row_height
            };
            w.we_mut(self.unit).push_height(now - self.row_height, height);
            pushes.push(now - self.row_height);
        }
        self.land(w, holder, serial);
        if self.counter > 0 {
            self.counter -= STEP_MS;
            return;
        }
        schedule_own(w, holder, self.row, g.on_ground);
        finish_base(w, holder, serial);
        w.we_mut(self.unit).flying_height_override = 0;
        if g.reset_path_when_back_to_ground && character_entity::movement_on(w, self.unit) {
            w.ch_mut(self.unit).reset_route();
        }
    }

    fn land(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {
        let (x, y) = {
            let v = &w.we(self.unit).view;
            (v.x, v.y)
        };
        let grid = &w.grid;
        let to = relocation::unpack_y(relocation::relocate(
            grid.width,
            grid.height,
            x,
            y,
            -1,
            |c: i32, r: i32| grid.water(c, r),
        ));
        if to == y {
            return;
        }
        let t = row_of(w, self.row).transition_duration_ms;
        let share = if self.counter < 0 {
            0
        } else if self.counter > t {
            to - y
        } else {
            divide((to - y) * self.counter, t)
        };
        w.we_mut(self.unit).view.y = y + share;
    }
}

fn divide(dividend: i32, divisor: i32) -> i32 {
    if divisor == 0 { 0 } else { dividend.wrapping_div(divisor) }
}
