//! An arc pull's run on its object: the landing fixed at the start, then one straight-line step a
//! tick, `from + (to - from) * step / steps` truncated (BKP1/BKP4 deltas), the landing action last.

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY, TICK_MS};
use crate::battle::action::action_instance::{ActionInstance, finish_base};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_run::Run;
use crate::battle::action::pull::arc_pull::ArcPull;
use crate::battle::action::pull::landing;
use crate::battle::action::functions::BindingKind;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::math::fixed_math;

#[derive(Clone, Debug, Default)]
pub struct ArcPullRun {
    pub unit: EntityRef,
    pub cause: Option<EntityRef>,
    pub from: (i32, i32),
    pub to: (i32, i32),
    pub steps: i32,
    pub step: i32,
    pub on_landing: Option<String>,
    pub lone: bool,
    pub peak_height: i32,
    pub peak_height_cap: i32,
}

pub fn start(
    w: &mut BattleWorld,
    me: ActionRef,
    pull: &ArcPull,
    unit: EntityRef,
    cause: Option<EntityRef>,
    context: Option<ContextRef>,
) -> Option<ActionInstance> {
    let c = &pull.columns;
    let name = &pull.row.name;
    // A building is not moved (BKP1's Cannon keeps its ring slot), but libg 0x12cded0 ORs GameTagsToSet
    // (0x1298608) first and finishes, so the tags hold until the next run pass (EG1: a tower's NO_ATTACK tick).
    if !w.as_we(unit).is_some_and(|e| e.has_movement_component()) {
        let mut done = ActionInstance::new(w, me, Run::ArcPullRun(Box::default()));
        done.finish();
        return Some(done);
    }
    let (k, count, (x, y)) = match c.list_key {
        Some(list_key) => {
            let Some(context) = context else {
                crate::refuse!("{name} pulls with no action context, not modelled");
            };
            let list = w.context(context).list(list_key);
            let Some(k) = list.iter().position(|&o| o == unit) else {
                crate::refuse!("{name} pulls {}, which its target list does not hold, not modelled", w.we(unit).name());
            };
            (k, list.len() as i32, (c.x.get_as_int(w), c.y.get_as_int(w)))
        }
        None => (0, 1, lone_start(w, name, pull, unit, cause)?),
    };
    let radius = c.spread_radius.get_as_int(w);
    let (sx, sy) = landing::ring_slot(x, y, radius, k as i32, count);
    let to = landing::landed(w, name, sx, sy, c.avoid_water, c.avoid_blocked);
    let time = c.time_ms.get_as_int(w);
    if time < TICK_MS || time % TICK_MS != 0 {
        crate::refuse!("{name} pulls over {time} ms, not a whole number of ticks, not modelled");
    }
    w.stop_jump_or_dash(unit);
    // libg 0x12cded0 stops the unit's pushback (0x1301be4); a rider's, which its own visit never ends, matters (RP4).
    if let Some(u) = w.ch_mut(unit).unit.as_mut() {
        u.movement.stop_pushback();
    }
    let view = &w.we(unit).view;
    let from = (view.x, view.y);
    if !w.holder.pull_collides_on_start {
        raise_physical(w, unit);
    }
    if let Some(on_start) = &c.on_pull_start {
        schedule_on(w, unit, on_start, cause);
    }
    let (steps, on_landing, lone) = (time / TICK_MS, c.on_landing.clone(), c.list_key.is_none());
    let (peak_height, peak_height_cap) = (c.peak_height, c.peak_height_cap);
    let run = ArcPullRun { unit, cause, from, to, steps, step: 0, on_landing, lone, peak_height, peak_height_cap };
    Some(ActionInstance::new(w, me, Run::ArcPullRun(Box::new(run))))
}

/// libg 0x12cded0's lone pull: none for a unit underground (state 7, the run ends at once); (X, Y)
/// read on the instigator's holder while it lives, else on the unit's own. A rider is pulled like any unit
/// (0x12cded0 reads no parent; its carrier re-seats it each step; crafts RP1-RP3).
fn lone_start(
    w: &mut BattleWorld,
    name: &str,
    pull: &ArcPull,
    unit: EntityRef,
    cause: Option<EntityRef>,
) -> Option<(i32, i32)> {
    let state = w.we(unit).view.state;
    if state == states::INGAME_PATHFIND {
        return None;
    }
    if state == states::JUMPING || state == states::DASHING {
        crate::refuse!("{name} pulls {}, jumping or dashing, which no native covers for a lone pull", w.we(unit).name());
    }
    let c = &pull.columns;
    let Some(on) = cause.filter(|&e| w.live_or_queued(w.base_id(e)).is_some()) else {
        return Some((c.x.get_as_int(w), c.y.get_as_int(w)));
    };
    let kind = match w.slot(on) {
        Slot::Projectile(_) => BindingKind::Projectile,
        Slot::AreaEffect(_) => BindingKind::AreaEffect,
        Slot::Character(_) | Slot::Tower(_) => BindingKind::World,
        Slot::ActionOwner(_) => crate::refuse!("{name} reads its point on an action owner, not modelled"),
    };
    Some((c.x.get_as_int_on(w, on, kind), c.y.get_as_int_on(w, on, kind)))
}

/// A pulled unit pushes nothing and is pushed by nothing in flight (BKP4B: the surfaced Miner).
fn raise_physical(w: &mut BattleWorld, unit: EntityRef) {
    let entity = &mut w.ch_mut(unit).entity;
    let tag = entity.view.flag_bits.disable_physical();
    entity.raise_watched(tag);
}

fn schedule_on(w: &mut BattleWorld, unit: EntityRef, row: &str, cause: Option<EntityRef>) {
    let action = world_entity::build_action(w, unit, row);
    let holder = world_entity::action_holder(w, unit);
    action_holder::schedule_caused(w, holder, action, OWN_DELAY, false, cause);
}

impl ArcPullRun {
    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if self.lone && w.we(self.unit).view.state == states::INGAME_PATHFIND {
            crate::refuse!("a pull of {} goes underground mid-flight, whose interruption is not modelled", w.we(self.unit).name());
        }
        self.step += 1;
        let lerp = |a: i32, b: i32| a + (b - a) * self.step / self.steps;
        let (x, y) = (lerp(self.from.0, self.to.0), lerp(self.from.1, self.to.1));
        raise_physical(w, self.unit);
        w.ch_mut(self.unit).warp_to(x, y);
        if self.peak_height != 0 {
            self.push_arc_height(w);
        }
        if self.step < self.steps {
            return;
        }
        w.ch_mut(self.unit).reset_route();
        if let Some(on_landing) = self.on_landing.clone() {
            schedule_on(w, self.unit, &on_landing, self.cause);
        }
        finish_base(w, holder, serial);
    }

    /// libg ArcPull_update 0x12ce230: height ArcPull_height 0x118f204 (sine of step/steps of a half turn), pushed
    /// with PeakHeightCap or, without one, the unit's base height plus it (GameObject_pushHeight 0x12bc424).
    fn push_arc_height(&self, w: &mut BattleWorld) {
        let degrees = i64::from(self.step) * 180 / i64::from(self.steps);
        let degrees = i32::try_from(degrees).expect("a pull angle within a half turn");
        let height = fixed_math::sine1024(degrees) * self.peak_height / 1024;
        if height == 0 {
            return;
        }
        let entity = &mut w.ch_mut(self.unit).entity;
        let cap = if self.peak_height_cap >= 1 { self.peak_height_cap } else { entity.view.z + height };
        entity.push_height(height, cap);
    }
}
