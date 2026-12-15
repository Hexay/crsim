//! The evolved Mega Knight's uppercut on its character: the target taken at the start, the push
//! toward the nearest tower, the action on the target, the wait for the delay and the ends.

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance;
use crate::battle::action::action_owner::name_of;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::action::mega_knight_uppercut::MegaKnightUppercut;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity::{self, MOVEMENT_SLOT, TARGETING_SLOT};
use crate::battle::unit::world_entity;
use crate::pathfinding::entity_flags::EntityFlags;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::target::range_test;

const STEP_MS: i32 = 50;
const UNSET: i64 = 0xffff_ffff;

#[derive(Clone, Debug, Default)]
pub struct UppercutRun {
    /// The MegaKnightUppercut action.
    pub row: ActionRef,
    /// The CharacterEntity the run is on.
    pub unit: EntityRef,
    pub target: Option<EntityRef>,
    pub pushed: bool,
    pub delay: i32,
    /// Starts at `UNSET` (the constructor sets it).
    pub best: i64,
    pub vx: i32,
    pub vy: i32,
    pub push_point: Option<[i32; 4]>,
    /// Construction finished the run before it was listed; the caller sets its instance's
    /// `finished` from this.
    pub finished_at_start: bool,
}

fn columns(w: &BattleWorld, row: ActionRef) -> MegaKnightUppercut {
    match w.tree(row.tree).get(row.id) {
        Action::MegaKnightUppercut(a) => a.clone(),
        _ => unreachable!("an UppercutRun's action is a MegaKnightUppercut"),
    }
}

impl UppercutRun {
    /// Gotcha: construction may `finish()` the run before it is listed; the caller's instance
    /// carries that (`finished_at_start`).
    pub fn new(
        w: &mut BattleWorld,
        row: ActionRef,
        unit: EntityRef,
        phase: i32,
        instigator: Option<EntityRef>,
    ) -> Self {
        let mut run = UppercutRun { row, unit, best: UNSET, ..Default::default() };
        // The run raises no tags of its own as it starts: the row's own, which the runtime sets on the
        // run, hold the unit while it is listed. From here on each pre-hook tells the observers how the
        // hold part of the unit's word changes.
        w.ch_mut(unit).entity.watch_tags();
        run.target = character_entity::current_target(w, unit);
        let Some(target) = run.target else {
            crate::refuse!(
                "{} starts on {} without a current target, which reads its previous reference, not modelled",
                name_of(w, row),
                w.ch(unit).entity.name()
            );
        };
        if !w.we(target).has_movement_component() {
            run.finished_at_start = true;
        }
        let (id, name) = (w.base_id(unit), name_of(w, row));
        let instigator = instigator.map(|e| w.base_id(e));
        let target_id = w.base_id(target);
        w.events.uppercut_started(w.tick, id, &name, phase, instigator, target_id, run.finished_at_start);
        run
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let before = self.delay;
        self.push_point = None;
        let outcome: String;
        if self.target.is_none() {
            outcome = "no target".to_owned();
            action_instance::finish_base(w, holder, serial);
        } else if !self.pushed {
            self.pushed = true;
            if !self.push_target(w) {
                outcome = "push refused".to_owned();
                action_instance::finish_base(w, holder, serial);
            } else {
                let row = columns(w, self.row);
                // The one tag the run raises itself, for one step, and only as the row asks.
                if row.lock_target_after_uppercut {
                    let lock = self.bits(w).lock_target();
                    w.ch_mut(self.unit).entity.raise_watched(lock);
                }
                self.delay = row.dash_follow_up_delay_ms;
                if self.delay != 0 {
                    outcome = "pushed".to_owned();
                } else {
                    outcome = "pushed, no delay".to_owned();
                    action_instance::finish_base(w, holder, serial);
                }
            }
        } else {
            outcome = self.hold(w, holder, serial);
        }
        let finished = action_instance::listed(w, holder, serial).finished;
        if before != self.delay || self.push_point.is_some() || finished {
            let id = w.base_id(self.unit);
            let point = self.push_point;
            w.events.uppercut_stepped(w.tick, id, self.delay, finished, &outcome, point.as_ref().map(|p| &p[..]));
        }
    }

    pub fn hold(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) -> String {
        let Some(current) = character_entity::current_target(w, self.unit) else {
            action_instance::finish_base(w, holder, serial);
            return "owner without a target".to_owned();
        };
        let target = self.target.expect("hold runs with a target");
        if w.ch(self.unit).entity.base.is_active(TARGETING_SLOT) && w.base_id(current) != w.base_id(target) {
            if range_test::reference_in_range(&w.ch(self.unit).entity.targeting, current, 0, &*w) {
                action_instance::finish_base(w, holder, serial);
                return "other target in range".to_owned();
            }
            character_entity::mark_target(w, self.unit, target, 0);
        }
        self.delay -= STEP_MS;
        if self.delay > 0 {
            return "waiting".to_owned();
        }
        // Without the follow-up dash, which the row refuses, the run ends with the delay.
        action_instance::finish_base(w, holder, serial);
        "delay over".to_owned()
    }

    pub fn push_target(&mut self, w: &mut BattleWorld) -> bool {
        let target = self.target.expect("pushTarget runs with a target");
        if !w.we(target).has_movement_component() {
            return false;
        }
        // The push point reads the target's state once and tests it for the lane switch alone: a
        // target switching lanes is neither pushed nor given the row's action, and the run ends.
        if w.we(target).view.state == grid_entity_state::INGAME_PATHFIND {
            return false;
        }
        let tx = w.we(target).view.x;
        let ty = w.we(target).view.y;
        for tower in w.princess_towers(w.we(target).side()) {
            self.nearer(w, tx, ty, tower);
        }
        let facing = world_entity::opposing(w.ch(self.unit).entity.side());
        let king = w.king_tower(facing);
        let Some(king) = king else {
            crate::refuse!(
                "{} pushes with no king facing {}, not modelled",
                name_of(w, self.row),
                w.ch(self.unit).entity.name()
            );
        };
        self.nearer(w, tx, ty, king);
        if self.best == UNSET {
            crate::refuse!(
                "{} finds no tower to push toward, which turns to the facing, not modelled",
                name_of(w, self.row)
            );
        }
        let mut px = tx;
        let mut py = ty;
        if (self.best as i32) >= 1 {
            let root = fixed_math::isqrt(self.best as i32);
            let offset = columns(w, self.row).push_radius_directional_offset;
            px = offset * self.vx / root + tx;
            py = self.vy * offset / root + ty;
        }
        self.push_point = Some([px, py, self.vx, self.vy]);
        let ran = self.push(w, px, py);
        self.vx = 0;
        self.vy = 0;
        self.best = UNSET;
        ran
    }

    pub fn nearer(&mut self, w: &BattleWorld, tx: i32, ty: i32, tower: EntityRef) {
        let dx = tx - w.we(tower).view.x;
        let dy = ty - w.we(tower).view.y;
        let squared = i64::from(dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) as u32);
        if self.best > squared {
            self.best = squared;
            self.vx = dx;
            self.vy = dy;
        }
    }

    pub fn push(&mut self, w: &mut BattleWorld, x: i32, y: i32) -> bool {
        let target = self.target.expect("push runs with a target");
        let row = columns(w, self.row);
        if w.as_ch(target).is_none() {
            crate::refuse!(
                "{} pushes {}, which is not a character, not modelled",
                row.row.name,
                w.we(target).name()
            );
        }
        let pushed_unit = target;
        if !w.ch(pushed_unit).entity.base.is_active(MOVEMENT_SLOT) {
            return false;
        }
        // A clone pushed by the uppercut, and knocked by its action on the targets, is held by no
        // recording; the knock is held on a clone only from the hero Giant's slap.
        if w.ch(pushed_unit).clone {
            crate::refuse!(
                "{} pushes the clone {}, which is not modelled",
                row.row.name,
                w.ch(pushed_unit).entity.name()
            );
        }
        // The uppercut asks the entry to refuse a target whose tag word holds NO_PUSHBACK, as a
        // counter's parry of the hit leaves it for the next step; no other push asks that. The entry
        // tests it after its pushback-in-flight refusal, and both refuse with nothing changed, so the
        // order does not show.
        let view = &w.ch(pushed_unit).entity.view;
        let entered = if (view.flags & view.flag_bits.no_pushback()) != 0 {
            0
        } else {
            character_entity::push_entry(
                w,
                pushed_unit,
                x,
                y,
                row.push_back_strength,
                true,
                row.distance_proportional_push,
                row.reset_pushback_if_stronger,
            )
        };
        if entered == 0 && row.only_run_action_on_pushback {
            return false;
        }
        if let Some(on_targets) = row.action_on_targets {
            let name = w.tree(self.row.tree).get(on_targets).name().to_owned();
            let built = world_entity::build_action(w, pushed_unit, &name);
            let pushed_holder = world_entity::action_holder(w, pushed_unit);
            let cause = world_entity::action_holder(w, self.unit);
            action_holder::schedule_caused(w, pushed_holder, built, OWN_DELAY, false, Some(cause));
        }
        // A push the entry took clears the target's avoidance blend, as the row's
        // ResetAvoidanceAtPushback says (true unless the row turns it off), so no push step is turned
        // by the way it was steering: it flies straight toward its tower.
        if entered == 1 && row.reset_avoidance_at_pushback {
            w.ch_mut(pushed_unit).unit.as_mut().expect("a unit with a movement component").movement.avoidance_blend = 0;
        }
        entered == 1
    }

    pub fn object_left(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32, left_id: i32) {
        if let Some(target) = self.target
            && w.base_id(target) == left_id
        {
            let (id, tid) = (w.base_id(self.unit), w.base_id(target));
            w.events.uppercut_target_left(w.tick, id, tid);
            self.target = None;
        }
    }

    pub fn bits(&self, w: &BattleWorld) -> &'static EntityFlags {
        w.ch(self.unit).entity.view.flag_bits
    }
}
