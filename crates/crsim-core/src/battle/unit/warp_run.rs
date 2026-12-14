//! A warp's flight on its character: the destination (a target it follows, or a point), the
//! accelerate-and-brake steps, the arrival's path, target and end action.

use crate::battle::action::action_holder::{self as ah, OWN_DELAY};
use crate::battle::action::action_instance::{action, finish_base};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::action::warp_character::{WarpCharacter, WarpCharacterFlight};
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::{character_entity, character_spawns, world_entity};
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::target::reference_validator::MODE_RECHECK;

/// `row` and `flight` are the instance's action's (a WarpCharacter).
#[derive(Clone, Debug, Default)]
pub struct WarpRun {
    /// The CharacterEntity the run is on.
    pub unit: EntityRef,
    pub target: Option<EntityRef>,
    pub dest_x: i32,
    pub dest_y: i32,
    pub speed: i32,
    /// `unit` is an AreaEffectEntity (an AbsoluteWarp's): no tags, facing, path or target.
    pub area: bool,
}

/// The run's WarpCharacter, read across calls that take `w`.
fn with_row<R>(w: &BattleWorld, row: ActionRef, f: impl FnOnce(&WarpCharacter) -> R) -> R {
    let tree = w.tree(row.tree);
    let Action::WarpCharacter(r) = tree.get(tree.resolve(row.id)) else {
        panic!("a WarpCharacter action");
    };
    f(r)
}

fn flight(w: &BattleWorld, row: ActionRef) -> WarpCharacterFlight {
    with_row(w, row, |r| r.flight.clone().expect("a warp with a flight"))
}

impl WarpRun {
    pub fn new(
        w: &mut BattleWorld,
        row: ActionRef,
        unit: EntityRef,
        target: Option<EntityRef>,
        last_x: i32,
        last_y: i32,
    ) -> Self {
        // InjectedCharacter: the target's position now, or the last one recorded for it.
        let dest_x = target.map_or(last_x, |t| w.we(t).view.x);
        let dest_y = target.map_or(last_y, |t| w.we(t).view.y);
        let mut run = WarpRun {
            unit,
            target,
            dest_x,
            dest_y,
            speed: 0,
            area: false,
        };
        run.add_offsets(w, row);
        let (reset, name) = with_row(w, row, |r| (r.columns.reset_pending_damage, r.row.name.clone()));
        if reset {
            character_spawns::reset_pending_damage_at_warp(w, unit, &name);
        }
        run
    }

    /// An area effect's AbsoluteWarp to (x, y); its ResetPendingDamageAtWarp slot is a no-op.
    pub fn to_point(w: &BattleWorld, row: ActionRef, area: EntityRef, x: i32, y: i32) -> Self {
        let mut run = WarpRun {
            unit: area,
            target: None,
            dest_x: x,
            dest_y: y,
            speed: 0,
            area: true,
        };
        run.add_offsets(w, row);
        run
    }

    fn position(&self, w: &BattleWorld) -> (i32, i32) {
        if self.area {
            let a = w.aoe(self.unit);
            (a.x, a.y)
        } else {
            let view = &w.we(self.unit).view;
            (view.x, view.y)
        }
    }

    fn place(&self, w: &mut BattleWorld, x: i32, y: i32) {
        if self.area {
            let a = w.aoe_mut(self.unit);
            (a.x, a.y, a.view.x, a.view.y) = (x, y, x, y);
        } else {
            w.ch_mut(self.unit).warp_to(x, y);
        }
    }

    pub fn step_tags(&self, w: &BattleWorld) -> i64 {
        let bits = &w.we(self.unit).view.flag_bits;
        bits.no_attack() | bits.disable_physical() | bits.no_damage() | bits.untargetable() | bits.warp()
    }

    pub fn add_offsets(&mut self, w: &BattleWorld, row: ActionRef) {
        let flight = flight(w, row);
        self.dest_x += flight.offset_x;
        let side = if self.area { w.aoe(self.unit).side } else { w.we(self.unit).side() };
        self.dest_y += if side == 0 { flight.offset_y } else { -flight.offset_y };
    }

    pub fn object_left(
        &mut self,
        w: &mut BattleWorld,
        _holder: EntityRef,
        _serial: u32,
        left_id: i32,
    ) {
        if let Some(target) = self.target
            && w.base_id(target) == left_id
        {
            self.target = None;
        }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let row = action(w, holder, serial);
        if let Some(target) = self.target {
            self.dest_x = w.we(target).view.x;
            self.dest_y = w.we(target).view.y;
            self.add_offsets(w, row);
        }
        let flight = flight(w, row);
        let acc = flight.acceleration;
        let top = flight.speed_per_step;
        let (ux, uy) = self.position(w);
        let mut vec = [self.dest_x - ux, self.dest_y - uy];
        let left = fixed_math::guarded_sum_of_squares(vec[0], vec[1]);
        let cur = self.speed;
        // The steps the speed takes to brake to 0, and the distance it covers meanwhile, squared.
        let steps = fixed_math::div_or_zero(cur + acc - 1, acc);
        let mut brake = steps.wrapping_mul(cur).wrapping_sub(fixed_math::div_or_zero(
            steps.wrapping_mul(acc).wrapping_mul(steps - 1),
            2,
        ));
        brake = brake.wrapping_mul(brake);
        let next = if left > brake {
            if cur + acc < top { cur + acc } else { top }
        } else {
            (cur - acc).max(0)
        };
        self.speed = next;
        if next == 0 || left < next.wrapping_mul(next) {
            self.arrive(w, holder, serial);
            return;
        }
        fixed_math::normalize(&mut vec, next);
        if self.area {
            self.place(w, vec[0] + ux, vec[1] + uy);
            return;
        }
        let tags = self.step_tags(w);
        let (dest_x, dest_y) = (self.dest_x, self.dest_y);
        let unit = w.ch_mut(self.unit);
        unit.warp_to(vec[0] + ux, vec[1] + uy);
        unit.raise_warp_tags(tags);
        unit.face_toward(dest_x, dest_y);
    }

    pub fn arrive(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let row = action(w, holder, serial);
        self.place(w, self.dest_x, self.dest_y);
        if self.area {
            finish_base(w, holder, serial);
            return;
        }
        let (reset_path, reset_target) = with_row(w, row, |r| (r.columns.reset_path, r.columns.reset_target));
        let flight = flight(w, row);
        if reset_path {
            w.ch_mut(self.unit).reset_route();
        }
        if reset_target {
            w.ch_mut(self.unit).reset_target_after_warp();
        } else if flight.force_keep_target {
            let keep = match self.target {
                Some(target) if character_entity::selection_validate(w, self.unit, Some(target), MODE_RECHECK) => {
                    Some(target)
                }
                _ => None,
            };
            world_entity::warp_reference(w, self.unit, keep);
        }
        if let Some(on_end) = &flight.on_warp_end {
            let end = world_entity::build_action(w, self.unit, on_end);
            ah::schedule_caused(w, holder, end, OWN_DELAY, false, Some(holder));
        }
        finish_base(w, holder, serial);
    }
}
