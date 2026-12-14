//! The blowdart controller's run: the darts thrown, the stack and its timer, the thrower, the
//! areas it dropped and their copies of the run (`BlowdartControllerRunCopy`).

use crate::battle::action::action_holder;
use crate::battle::action::action_instance::{ActionInstance, finish_base};
use crate::battle::action::action_owner::{self, OwnerClass};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::Action;
use crate::battle::action::blowdart_controller::BlowdartController;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

const STEP_MS: i32 = 50;

/// The world is the `w` every method takes.
#[derive(Clone, Debug, Default)]
pub struct BlowdartControllerRun {
    /// The BlowdartController action.
    pub controller: ActionRef,
    pub owner: EntityRef,
    pub darts: i32,
    pub stack: i32,
    pub maxed: bool,
    pub timer: i32,
    pub thrower: i32,
    pub left_ms: i32,
    pub active: bool,
    pub counts_hits: bool,
    pub thrower_gone: bool,
    pub areas: Vec<i32>,
    pub level_index: i32,
    pub packed_level: i32,
    pub side: i32,
}

/// The controller row of a controller run or copy.
pub(crate) fn controller_of(w: &BattleWorld, controller: ActionRef) -> BlowdartController {
    let tree = w.tree(controller.tree);
    let Action::BlowdartController(c) = tree.get(tree.resolve(controller.id)) else {
        panic!("a BlowdartController action");
    };
    c.clone()
}

impl BlowdartControllerRun {
    pub fn new(
        w: &mut BattleWorld,
        controller: ActionRef,
        owner: EntityRef,
        instigator: Option<EntityRef>,
    ) -> Self {
        let cause = instigator.and_then(|i| action_holder::owner(w, i));
        let class = cause.map(|c| OwnerClass::of(w, c));
        let is_world = class.is_some_and(OwnerClass::world);
        let is_dart = class == Some(OwnerClass::Projectile);
        if !is_world && !is_dart {
            crate::refuse!(
                "{} started by something other than a unit or a dart, not modelled",
                controller_of(w, controller).row.name
            );
        }
        let cause = cause.expect("a cause");
        let mut run = BlowdartControllerRun { controller, owner, ..Default::default() };
        run.left_ms = run.duration(w);
        run.thrower = action_owner::action_id(w, cause);
        run.packed_level =
            if is_world { w.we(cause).packed_level } else { w.proj(cause).packed_level };
        run.side = if is_world {
            action_owner::action_team(w, cause)
        } else {
            w.proj(cause).side & 1
        };
        run.darts += 1;
        run.stack_step(w);
        run.level_index = i32::from(run.maxed) + run.stack - 1;
        if is_dart {
            run.active = true;
            run.counts_hits = true;
            run.thrower = w.proj(cause).owner_id;
            run.drop(w);
        }
        run
    }

    fn duration(&self, w: &BattleWorld) -> i32 {
        let columns = controller_of(w, self.controller).columns;
        if w.we(self.owner).target_view.crown_tower(w) && columns.crown_tower_duration_ms != -1 {
            columns.crown_tower_duration_ms
        } else {
            columns.duration_ms
        }
    }

    pub fn same_run(
        &self,
        w: &BattleWorld,
        _holder: EntityRef,
        _serial: u32,
        instigator: Option<EntityRef>,
    ) -> bool {
        let Some(cause) = instigator.and_then(|i| action_holder::owner(w, i)) else {
            return false;
        };
        match OwnerClass::of(w, cause) {
            OwnerClass::Projectile => w.proj(cause).owner_id == self.thrower,
            OwnerClass::Character => w.base_id(cause) == self.thrower,
            _ => false,
        }
    }

    pub fn next_dart_special(&self, w: &BattleWorld) -> bool {
        let columns = controller_of(w, self.controller).columns;
        !self.maxed && self.darts + 1 >= columns.stack_amount_checks[self.stack as usize]
    }

    pub fn count_dart(&mut self, w: &mut BattleWorld) {
        self.darts += 1;
        self.stack_step(w);
    }

    fn stack_step(&mut self, w: &mut BattleWorld) {
        if self.maxed {
            return;
        }
        let columns = controller_of(w, self.controller).columns;
        if self.darts < columns.stack_amount_checks[self.stack as usize] {
            return;
        }
        self.stack += 1;
        if !self.thrower_gone
            && let Some(unit) = w.live_object(self.thrower)
        {
            match OwnerClass::of(w, unit) {
                c if c.world() => self.packed_level = w.we(unit).packed_level,
                OwnerClass::Projectile => self.packed_level = w.proj(unit).packed_level,
                _ => {}
            }
        }
        if self.stack >= columns.max_stacks {
            self.stack -= 1;
            self.maxed = true;
        }
    }

    pub fn retrigger(
        &mut self,
        w: &mut BattleWorld,
        _holder: EntityRef,
        _serial: u32,
        instigator: Option<EntityRef>,
    ) {
        let cause = instigator.and_then(|i| action_holder::owner(w, i));
        if cause.is_some_and(|c| OwnerClass::of(w, c) == OwnerClass::Projectile) {
            if self.counts_hits {
                self.darts += 1;
            }
            if !self.active {
                self.active = true;
                self.drop(w);
            }
        }
        if self.left_ms <= 0 {
            self.drop(w);
        }
        self.left_ms = self.duration(w);
        self.stack_step(w);
        self.level_index = i32::from(self.maxed) + self.stack - 1;
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if !self.active {
            return;
        }
        self.left_ms -= STEP_MS;
        if self.left_ms <= 0 {
            if self.areas.is_empty() {
                finish_base(w, holder, serial);
            }
            self.timer = 0;
            return;
        }
        self.timer += STEP_MS;
        let interval = controller_of(w, self.controller).columns.spawn_interval_ms;
        if self.timer - interval >= 0 {
            self.timer -= interval;
            self.drop(w);
        }
    }

    pub fn object_left(
        &mut self,
        _w: &mut BattleWorld,
        _holder: EntityRef,
        _serial: u32,
        left_id: i32,
    ) {
        if left_id == self.thrower {
            self.thrower_gone = true;
        }
        if let Some(at) = self.areas.iter().position(|a| *a == left_id) {
            self.areas.remove(at);
        }
    }

    fn drop(&mut self, w: &mut BattleWorld) {
        let controller = controller_of(w, self.controller);
        let rows = &controller.columns.aeo_list;
        let last = i32::try_from(rows.len()).expect("fewer than 2^31 rows") - 1;
        let index = (i32::from(self.maxed) + self.stack - 1).min(last);
        if index < 0 {
            crate::refuse!(
                "{} drops an area before its first stack, not modelled",
                controller.row.name
            );
        }
        let (x, y) = {
            let v = &w.we(self.owner).view;
            (v.x, v.y)
        };
        let area = w.create_area_effect(
            &rows[index as usize],
            x,
            y,
            self.side,
            self.packed_level,
            None,
            "action",
            &controller.row.name,
        );
        let area_id = w.base_id(area);
        let copy = BlowdartControllerRunCopy::new(self.level_index, self.thrower, area_id);
        let made = ActionInstance::new(
            w,
            self.controller,
            Run::BlowdartControllerRunCopy(Box::new(copy)),
        );
        action_holder::list(w, area, made);
        self.areas.push(area_id);
    }
}

/// `BlowdartControllerRun.Copy`: the controller's copy on an area it dropped.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlowdartControllerRunCopy {
    pub level_index: i32,
    pub thrower: i32,
    pub area_id: i32,
}

impl BlowdartControllerRunCopy {
    pub fn new(level_index: i32, thrower: i32, area_id: i32) -> Self {
        BlowdartControllerRunCopy {
            level_index,
            thrower,
            area_id,
        }
    }

    pub fn update(&mut self, _w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {}
}
