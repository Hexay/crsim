//! The hero Barbarian Barrel's re-roll on its character: the lock claim, the step forward to the
//! spawn delay, the rolling projectile it rides and the end as the roll leaves. A deflected roll
//! (Monk) takes the barbarian to the deflector's side; ending on an odd count it also runs
//! OnDeflectedAction (the Naked row swap).

use crate::battle::action::action_holder::{self as ah, OWN_DELAY};
use crate::battle::action::action_instance::{action, finish_base};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::barb_barrel_hero_re_roll::BarbBarrelHeroReRoll;
use crate::battle::action::battle_action::Action;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity;
use crate::pathfinding::grid::relocation;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::r#move::movement_state::MovementState;

const STEP_MS: i32 = 50;
const CHANNEL: i32 = 0;
const PRIORITY: i32 = 1000;
const FLAGS: i32 = 2;

/// `row` is the instance's action (a BarbBarrelHeroReRoll).
#[derive(Clone, Debug, Default)]
pub struct BarbReRollRun {
    /// The CharacterEntity the run is on.
    pub unit: EntityRef,
    pub counter: i32,
    /// The ProjectileEntity it rides.
    pub projectile: Option<EntityRef>,
    pub launched: bool,
    pub deflections: i32,
}

/// The run's BarbBarrelHeroReRoll, read across calls that take `w`.
fn with_row<R>(w: &BattleWorld, row: ActionRef, f: impl FnOnce(&BarbBarrelHeroReRoll) -> R) -> R {
    let tree = w.tree(row.tree);
    let Action::BarbBarrelHeroReRoll(r) = tree.get(tree.resolve(row.id)) else {
        panic!("a BarbBarrelHeroReRoll action");
    };
    f(r)
}

impl BarbReRollRun {
    pub fn new(w: &mut BattleWorld, row: ActionRef, unit: EntityRef) -> Self {
        let counter = with_row(w, row, |r| r.columns.spawn_delay_ms);
        let id = w.base_id(unit);
        let locks = w.locks();
        if !locks.claim(id, id, CHANNEL) {
            locks.request(id, id, CHANNEL, PRIORITY, FLAGS);
        }
        let run = BarbReRollRun {
            unit,
            counter,
            projectile: None,
            launched: false,
            deflections: 0,
        };
        run.face_forward(w);
        run
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let unit = self.unit;
        if w.we(unit).hit_points.as_ref().is_some_and(|h| h.hit_points <= 0) {
            self.finish_run(w, holder, serial);
            return;
        }
        self.face_forward(w);
        let view = &w.we(unit).view;
        if (view.flags & view.flag_bits.captured()) != 0 {
            return;
        }
        self.counter = self.counter.max(STEP_MS) - STEP_MS;
        let row = action(w, holder, serial);
        let (offset_y, spawn_delay_ms, rolling_tags) = with_row(w, row, |r| {
            (r.columns.offset_y, r.columns.spawn_delay_ms, r.columns.rolling_tags)
        });
        if self.counter != 0 {
            // Backs off by the offset's share of a step, signed for the side: the offset is set for
            // side 0, toward its own side.
            let share = offset_y * STEP_MS / spawn_delay_ms;
            let sign = self.sign(w);
            let view = &mut w.we_mut(unit).view;
            view.y += sign * share;
            return;
        }
        if self.projectile.is_none() && !self.launched {
            self.launch(w, holder, serial);
        }
        let Some(projectile) = self.projectile else {
            self.finish_run(w, holder, serial);
            return;
        };
        let (px, py, deflections) = {
            let p = w.proj(projectile);
            (p.x, p.y, p.deflections)
        };
        let view = &mut w.we_mut(unit).view;
        view.x = px;
        view.y = py;
        w.we_mut(unit).raise_watched(rolling_tags);
        if deflections != self.deflections {
            self.deflections = deflections;
            self.join_projectile_side(w, projectile);
        }
    }

    // Native-derived: 16.635 native 20261129-180321, side flips on the deflect tick.
    /// A deflection hands the barbarian to the projectile's new side and cast, as it rides.
    fn join_projectile_side(&self, w: &mut BattleWorld, projectile: EntityRef) {
        let (side, cast_id) = {
            let p = w.proj(projectile);
            (p.side, p.cast_id)
        };
        let e = w.we_mut(self.unit);
        e.view.side = side;
        e.cast_id = cast_id;
    }

    pub fn launch(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let row = action(w, holder, serial);
        let (start, name, projectile_row) = with_row(w, row, |r| {
            (r.columns.on_re_roll_start_action, r.row.name.clone(), r.columns.re_roll_projectile.clone())
        });
        if let Some(start) = start {
            ah::schedule_caused(w, holder, row.sibling(start), OWN_DELAY, false, Some(holder));
        }
        let data = w.re_roll_projectile(&name, &projectile_row);
        let view = &w.we(self.unit).view;
        let x = view.x;
        let y = view.y;
        let z = view.z + view.height_offset;
        let hy = y + self.sign(w) * data.projectile_range;
        self.projectile = Some(w.launch_from_unit(self.unit, &data, x, y, z, x, hy));
        self.launched = true;
    }

    pub fn object_left(
        &mut self,
        w: &mut BattleWorld,
        holder: EntityRef,
        serial: u32,
        left_id: i32,
    ) {
        let Some(projectile) = self.projectile else {
            return;
        };
        if w.base_id(projectile) != left_id {
            return;
        }
        let row = action(w, holder, serial);
        let deflected = (w.proj(projectile).deflections & 1) != 0;
        self.projectile = None;
        let (end, on_deflected, deploy_duration_ms) = with_row(w, row, |r| {
            let c = &r.columns;
            (c.on_re_roll_end_action, c.on_deflected_action, c.deploy_duration_ms)
        });
        let unit_holder = self.unit;
        ah::holder_mut(w, unit_holder);
        if let Some(end) = end {
            ah::schedule_caused(w, unit_holder, row.sibling(end), OWN_DELAY, false, Some(unit_holder));
        }
        // Gotcha: an even count rolls home on its own side and keeps its row.
        if deflected && let Some(on_deflected) = on_deflected {
            ah::schedule_caused(w, unit_holder, row.sibling(on_deflected), OWN_DELAY, false, Some(unit_holder));
        }
        if deploy_duration_ms >= 1 {
            character_entity::deploy_for(w, self.unit, deploy_duration_ms);
        } else {
            w.we_mut(self.unit).view.deploy_countdown = deploy_duration_ms;
        }
        self.face_forward(w);
    }

    pub fn finish_run(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        finish_base(w, holder, serial);
        let id = w.base_id(self.unit);
        let locks = w.locks();
        if locks.claim(id, id, CHANNEL) {
            locks.release(id, id, CHANNEL);
        }
        let (x, y) = (w.we(self.unit).view.x, w.we(self.unit).view.y);
        let grid = &w.grid;
        let packed = relocation::relocate(grid.width, grid.height, x, y, -1, |c, r| grid.water(c, r));
        let view = &mut w.we_mut(self.unit).view;
        view.x = relocation::unpack_x(packed);
        view.y = relocation::unpack_y(packed);
    }

    pub fn face_forward(&self, w: &mut BattleWorld) {
        let sign = self.sign(w);
        let view = &mut w.we_mut(self.unit).view;
        view.dir_x = 0;
        view.dir_y = sign * MovementState::DIRECTION_SCALE;
    }

    pub fn sign(&self, w: &BattleWorld) -> i32 {
        if (w.we(self.unit).side() & 1) == 0 { 1 } else { -1 }
    }
}
