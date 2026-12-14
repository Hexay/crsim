//! Fly-back, tunnel and deploy starts, clones and CloneMove.
//! split: clone/copies.rs holds markClone through cloneRow.

mod copies;

pub use copies::*;

use crate::battle::action::action_holder::holder_mut;
use crate::battle::action::action_instance::{self, ActionInstance};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, defaults};
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::r#move::single_node_route;
use crate::pathfinding::r#move::speed_globals::SpeedGlobals;

use super::{CLONE_MOVE_PARENT, CharacterEntity, DEATH_PUSHBACK_STEP};

/// A character's clone move, held by an ActionInstance as `Run::CloneMove`.
/// `owner` is the outer CharacterEntity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloneMove {
    pub owner: EntityRef,
    pub duration_ms: i32,
    pub elapsed_ms: i32,
}

impl CloneMove {
    pub const STEP_MS: i32 = 50;

    /// The run's
    /// ActionInstance part (addTags, finish) is reached by `serial`.
    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        self.elapsed_ms += Self::STEP_MS;
        if self.elapsed_ms < self.duration_ms {
            return;
        }
        let me = self.owner;
        let view = &w.ch(me).entity.view;
        if view.deploy_countdown > 0 {
            let no_move = view.flag_bits.no_move();
            action_instance::add_tags(w, holder, serial, no_move);
            return;
        }
        let resumed = view.state == states::CLONE_SETUP;
        if resumed {
            super::resume(w, me);
        }
        action_instance::finish(w, holder, serial);
        let id = w.base_id(me);
        w.events.clone_move_ended(w.tick, id, resumed);
    }
}

pub fn clone_move(w: &BattleWorld, owner: EntityRef, action: ActionRef) -> CloneMove {
    let tree = w.tree(action.tree);
    let Action::Clone(clone) = tree.get(tree.resolve(action.id)) else {
        panic!("a CloneMove's action is a Clone");
    };
    CloneMove { owner, duration_ms: clone.clone_duration_ms, elapsed_ms: 0 }
}

impl CharacterEntity {
    pub fn fly_back_from(&mut self, from_x: i32, from_y: i32) {
        let movement = &mut self.unit.as_mut().expect("a character's grid unit state").movement;
        let view = &mut self.entity.view;
        let ring_x = view.x;
        let ring_y = view.y;
        movement.target_x = ring_x;
        movement.target_y = ring_y;
        view.x = from_x;
        view.y = from_y;
        view.prev_x = from_x;
        view.prev_y = from_y;
        let dx = i64::from(ring_x - from_x);
        let dy = i64::from(ring_y - from_y);
        movement.block_countdown =
            (fixed_math::isqrt_long(dx * dx + dy * dy) / i64::from(DEATH_PUSHBACK_STEP)) as i32;
        movement.pushback_budget = DEATH_PUSHBACK_STEP;
    }

    pub fn start_spawn_immunity(&mut self) {
        let timers = &mut self.unit.as_mut().expect("a character's grid unit state").timers;
        timers.spawn_immune = true;
        timers.spawn_immune_elapsed_ms = 0;
    }

    pub fn is_spawn_immune(&self) -> bool {
        self.unit.as_ref().expect("a character's grid unit state").timers.spawn_immune
    }

    pub fn set_start_on_admission(&mut self) {
        self.start_on_admission = self.entity.data.on_starting_action.is_some();
    }
}

pub fn tunnel_from(w: &mut BattleWorld, me: EntityRef, king_x: i32, king_y: i32, point_x: i32, point_y: i32) {
    let c = w.ch_mut(me);
    let flying_height = c.entity.data.flying_height;
    let view = &mut c.entity.view;
    view.state = states::MOVING;
    view.deploy_countdown = 0;
    view.x = king_x;
    view.y = king_y;
    view.z = flying_height;
    let movement = &mut super::unit_mut(w, me).movement;
    movement.explicit_x = point_x;
    movement.explicit_y = point_y;
    super::set_state(w, me, states::SPAWN_PATHFIND);
}

pub fn start_deploying(w: &mut BattleWorld, me: EntityRef) {
    super::set_state(w, me, states::DEPLOYING);
}

pub fn deploy_for(w: &mut BattleWorld, me: EntityRef, deploy_time_ms: i32) {
    if w.ch(me).entity.view.state != states::CLONE_SETUP {
        super::set_state(w, me, states::DEPLOYING);
    }
    w.ch_mut(me).entity.view.deploy_countdown = deploy_time_ms;
}

pub fn restore_state(w: &mut BattleWorld, me: EntityRef, state: i32, deploy_countdown_ms: i32) {
    w.ch_mut(me).entity.view.deploy_countdown = deploy_countdown_ms;
    super::set_state(w, me, state);
}

pub fn enter_clone_setup(w: &mut BattleWorld, me: EntityRef) {
    super::set_state(w, me, states::CLONE_SETUP);
    super::state_tail_gate(w, me);
}

pub fn enter_clone_setup_counted(w: &mut BattleWorld, me: EntityRef, deploy_countdown: i32, setup_first: bool) {
    if setup_first {
        super::set_state(w, me, states::CLONE_SETUP);
        count_deploy_from(w, me, deploy_countdown);
    } else {
        count_deploy_from(w, me, deploy_countdown);
        super::set_state(w, me, states::CLONE_SETUP);
    }
    super::state_tail_gate(w, me);
}

fn count_deploy_from(w: &mut BattleWorld, me: EntityRef, deploy_countdown: i32) {
    if deploy_countdown >= 1 && w.ch(me).entity.view.state != states::CLONE_SETUP {
        super::set_state(w, me, states::DEPLOYING);
    }
    w.ch_mut(me).entity.view.deploy_countdown = deploy_countdown;
}

pub fn start_clone_move(w: &mut BattleWorld, me: EntityRef, from_x: i32, from_y: i32, action: ActionRef) {
    let run = clone_move(w, me, action);
    let instance = ActionInstance::new(w, action, Run::CloneMove(Box::new(run)));
    let tree = w.tree(action.tree);
    let row_tags = defaults::tags(&tree, action.id);
    holder_mut(w, me).list(instance, row_tags);
    let c = w.ch(me);
    if !c.entity.view.movement_component || !c.entity.view.movement_active {
        return;
    }
    let mut direction = if CLONE_MOVE_PARENT && !c.clone { -1 } else { 1 };
    if (c.entity.side() & 1) == 0 {
        direction = -direction;
    }
    let step = direction * CELL_UNITS;
    let width = w.grid.width;
    let height = w.grid.height;
    let globals = SpeedGlobals::standard();
    let x = clamp_into(globals.clone_distance_x * step + from_x, width * CELL_UNITS - 1);
    let y = clamp_into(globals.clone_distance_y * step + from_y, height * CELL_UNITS - 1);
    let config = super::unit_ref(w, me).movement_config.clone();
    let mut movement = std::mem::replace(&mut super::unit_mut(w, me).movement, MovementState::new());
    movement.explicit_x = x;
    movement.explicit_y = y;
    single_node_route::set(&mut movement, &*w, me, &config, x, y, 1, width, height);
    super::unit_mut(w, me).movement = movement;
    let id = w.base_id(me);
    w.events.clone_move_started(w.tick, id, x, y);
}

pub fn clamp_into(value: i32, last: i32) -> i32 {
    if value > 0 { value.min(last) } else { 0 }
}

pub fn start(w: &mut BattleWorld, me: EntityRef) {
    if w.ch(me).entity.data.on_starting_action.is_none() {
        return;
    }
    super::starting_action(w, me);
}

pub fn on_registered(w: &mut BattleWorld, me: EntityRef) {
    world_entity::on_registered_base(w, me);
    if w.ch(me).start_on_admission {
        w.ch_mut(me).start_on_admission = false;
        super::starting_action(w, me);
    }
}
