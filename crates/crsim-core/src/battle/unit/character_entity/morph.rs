//! Morph, deploy gates, state queries and the hit's end.
//! Split: morph/hit_end.rs holds refuseHit, hitEnded and kamikazeDrain;
//! morph/state_hooks.rs postHook's state visit with the StateQueries hooks (`StateHooksHost`).

mod action;
mod hit_end;
mod state_hooks;

pub use action::*;
pub use hit_end::*;
pub use state_hooks::*;

use std::sync::Arc;

use crate::battle::data::client_17_456;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_spawns;
use crate::battle::unit::unit_data::UnitData;
use crate::battle::unit::world_entity::{combat_gate, take_hit_point_share};
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::grid::lane_assignment;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::r#move::movement_queries::MovementQueries;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::state::hide_handler;
use crate::pathfinding::state::state_queries::{StateQueries, TICK_MS};

use crate::battle::unit::world_entity::build_action;

use super::construct::construct_placed;
use super::{prepare_route, set_state};
use super::{CharacterEntity, DEPLOY_STEP_MS, MOVEMENT_SLOT, TARGETING_SLOT};

/// The `StateQueries` record's callbacks for one unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateHooksHost {
    pub me: EntityRef,
}

impl CharacterEntity {
    pub fn morphed_away(&mut self) {
        self.morphed = true;
    }

    pub(super) fn waiting(&self) -> bool {
        self.entity.view.state == states::WAITING_TO_DEPLOY
    }

    pub fn state_queries(&mut self) -> StateQueries {
        let movement = self.entity.view.movement_component;
        let deploy_step_ms = self.entity.buffs.speed(DEPLOY_STEP_MS);
        if self.state_queries.is_none()
            || self.state_queries_movement != movement
            || self.state_queries_deploy_step_ms != deploy_step_ms
        {
            self.state_queries = Some(self.build_state_queries(movement, deploy_step_ms));
            self.state_queries_movement = movement;
            self.state_queries_deploy_step_ms = deploy_step_ms;
        }
        self.state_queries.expect("built above")
    }

    /// (the hooks are `StateHooksHost`'s)
    fn build_state_queries(&self, movement: bool, deploy_step_ms: i32) -> StateQueries {
        let queries = StateQueries::for_unit_with_route(self.entity.side() & 1);
        StateQueries {
            team: queries.team,
            may_hold_route: movement,
            grid_allows_route: queries.grid_allows_route,
            grid_route_flag: queries.grid_route_flag,
            has_hit_points: self.entity.hit_points.is_some(),
            ability_cast_active: queries.ability_cast_active,
            protected_from_damage: queries.protected_from_damage,
            protection_applies: queries.protection_applies,
            goal_row: queries.goal_row,
            scaled_deploy_step_ms: deploy_step_ms,
        }
    }
}

/// `me` is the handle the made entity's slot will take (`EntityRef(w.slots.len())`).
pub fn morphed_from(w: &mut BattleWorld, me: EntityRef, old: EntityRef, data: Arc<UnitData>) -> CharacterEntity {
    let copies_buffs = client_17_456::plays(w.records().tables().version());
    crate::trace!(w, "Character_morph", w.base_id(old), data.name.as_str());
    let o = w.ch(old);
    let from = &o.entity.view;
    let refused = if o.parent.is_some() {
        Some("a unit that rides on another")
    } else if !o.entity.buffs.items.is_empty() && !copies_buffs {
        Some("a unit carrying buffs, which the new object would copy")
    } else if from.state != states::DEPLOYING && from.state != states::WAITING_TO_DEPLOY {
        Some("a unit out of the deploying and waiting states")
    } else if o.entity.data.rarity != data.rarity {
        Some("a row of another rarity")
    } else if !data.building {
        Some("a morph into a character")
    } else {
        None
    };
    if let Some(refused) = refused {
        crate::refuse!(
            "{} morphing into {} asks for {}, not modelled",
            o.entity.name(),
            data.name,
            refused
        );
    }
    let name = format!("{}_{}", o.entity.name(), data.name);
    let side = o.entity.side();
    // see morph/action.rs: Battle_createCharacter's edge inset and lane -1.
    let x = character_spawns::inset(from.x, w.tile_map.width());
    let y = character_spawns::inset(from.y, w.tile_map.height());
    let lane = if copies_buffs { lane_assignment::lane(w.tile_map, x, y, -1, 0) } else { from.lane };
    let (dir_x, dir_y) = (from.dir_x, from.dir_y);
    let (pending, pending_ms) = (from.pending_damage_amount, from.pending_damage_duration_ms);
    let level = packed_level::level(o.entity.packed_level);
    let made = construct_placed(w, data, name, side, x, y, level, lane, -1);
    assert_eq!(made, me, "the made entity's handle is the next slot");
    let view = &mut w.ch_mut(me).entity.view;
    view.state = states::STANDING;
    view.deploy_countdown = 0;
    view.dir_x = dir_x;
    view.dir_y = dir_y;
    // takeHitPointShare reads the made entity through its slot; the caller pushes it back after.
    take_hit_point_share(w, me, old);
    if copies_buffs {
        // 17.456 Character_morph 0x12a6df8 serializes the BuffComp across on every morph, as for ActionMorph.
        w.ch_mut(me).entity.buffs = w.ch(old).entity.buffs.clone();
    }
    let Some(Slot::Character(made)) = w.slots.pop() else {
        unreachable!("the made entity's slot")
    };
    let mut made = *made;
    // The damage on its way to the old unit passes to the new object with what is left of it.
    made.entity.add_pending_damage(pending, pending_ms);
    made
}

pub fn start_deploying_after_morph(w: &mut BattleWorld, me: EntityRef) {
    set_state(w, me, states::DEPLOYING);
}

pub fn deploy_gate(w: &mut BattleWorld, me: EntityRef) {
    let on = w.ch(me).entity.base.is_active(TARGETING_SLOT);
    combat_gate(w, me, on, |w| prepare_route(w, me));
}

pub fn entered_deploying(w: &mut BattleWorld, me: EntityRef) {
    let c = w.ch(me);
    let data = c.entity.data.clone();
    let clone = c.clone;
    if data.spawn_attach {
        character_spawns::attach_riders(w, me);
    }
    if data.pushes_on_deploy() && !clone {
        w.spawn_push(me);
    }
}

pub fn landing_end(w: &mut BattleWorld, me: EntityRef) {
    let c = w.ch_mut(me);
    if c.entity.base.is_active(TARGETING_SLOT) {
        let load_time_ms = c.entity.data.load_time_ms;
        // The live targeting is the entity's (see CharacterEntity::unit).
        c.entity.targeting.clear_attack();
        c.entity.targeting.load_timer_ms = load_time_ms;
    }
}

pub fn deploy_end_visit(w: &mut BattleWorld, me: EntityRef) {
    super::ability::state_tail_gate(w, me);
    if w.ch(me).entity.base.is_active(TARGETING_SLOT) {
        super::components::visit_targeting(w, me);
    }
    let (tick, id) = (w.tick(), w.base_id(me));
    w.events.deploy_end_visited(tick, id);
}

pub fn hide_visit(w: &mut BattleWorld, me: EntityRef) {
    let c = w.ch(me);
    let state = c.entity.view.state;
    let before = c.grid_unit().timers.hide_counter_ms;
    let step = c.entity.buffs.speed(TICK_MS);
    let data = c.entity.data.clone();
    let mut effects = Vec::new();
    let after = hide_handler::visit(
        before,
        state,
        step,
        data.hides_when_not_attacking,
        data.hide_time_ms,
        data.up_time_ms,
        data.building,
        &mut effects,
    );
    w.ch_mut(me).grid_unit_mut().timers.hide_counter_ms = after;
    let (tick, id) = (w.tick(), w.base_id(me));
    w.events.hide_visited(tick, id, state, before, after, step, &effects);
    // A row with no delay waits for the building's phase-3 pending pass of the tick.
    for effect in &effects {
        let hide = effect == hide_handler::HIDE_EFFECT;
        let column = if hide { "OnDisappearAction" } else { "OnAppearAction" };
        let action = if hide { &data.on_disappear_action } else { &data.on_appear_action };
        let Some(action) = action else {
            continue;
        };
        let row = build_action(w, me, action);
        let name = w.tree(row.tree).get(row.id).name().to_owned();
        let tick = w.tick();
        w.events.hiding_hook_scheduled(tick, id, column, &name);
        crate::battle::action::action_holder::holder_mut(w, me);
        crate::battle::action::action_holder::schedule_caused(
            w,
            me,
            row,
            crate::battle::action::action_holder::OWN_DELAY,
            false,
            Some(me),
        );
    }
}

pub fn moving_answer(w: &mut BattleWorld, me: EntityRef) -> i32 {
    let e = &w.ch(me).entity;
    if !e.has_movement_component() || !e.base.is_active(MOVEMENT_SLOT) {
        return 0;
    }
    if movement_speed_budget(w, me) > 0 { 1 } else { 0 }
}

/// `movementQueries().speedBudget()` (movementQueries :3708 is `with_movement_chain`'s).
fn movement_speed_budget(w: &mut BattleWorld, me: EntityRef) -> i32 {
    let mut movement = std::mem::replace(&mut super::unit_mut(w, me).movement, MovementState::new());
    let budget = super::with_movement_chain(w, me, &mut movement, |w, m, queries, _| {
        queries.speed_budget(&*w, m)
    });
    super::unit_mut(w, me).movement = movement;
    budget
}
