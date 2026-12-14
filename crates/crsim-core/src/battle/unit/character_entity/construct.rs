//! Constructors, the setter's hooks, the not-attacking buff
//! and the factories. The constructors put the entity into its slot and return its handle: the
//! constructor's tail (the starting buff) reaches the world, which needs the slot.
//! split: construct/setter_host.rs holds the SetterHost, construct/not_attacking.rs
//! the not-attacking buff.

mod not_attacking;
mod setter_host;

pub use not_attacking::*;
pub use setter_host::*;

use std::sync::Arc;

use crate::battle::battle_entity::BattleEntity;
use crate::battle::data::client_17_456;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_spawns;
use crate::battle::unit::unit_data::UnitData;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::grid_state_setter::{Casting, GridStateSetter};
use crate::pathfinding::grid_unit_state::GridUnitState;
use crate::pathfinding::r#move::movement_config::MovementConfig;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::state::state_timers::StateTimers;
use crate::pathfinding::state::state_visit_config::StateVisitConfig;
use crate::pathfinding::target::target_view::Acceptance;

use super::{CharacterEntity, HIT_POINTS_SLOT, MOVEMENT_SLOT, TARGETING_SLOT};

/// The world's `GridEntities::beside_building_answer` for a character.
pub fn beside_building_answer(w: &BattleWorld, me: EntityRef) -> bool {
    w.ch(me).entity.data.character_building
        && character_spawns::beside_another_building(w, me)
}

pub fn construct(
    w: &mut BattleWorld,
    data: Arc<UnitData>,
    name: String,
    side: i32,
    x: i32,
    y: i32,
    level: i32,
) -> EntityRef {
    construct_placed(w, data, name, side, x, y, level, -1, -1)
}

#[allow(clippy::too_many_arguments)]
pub fn construct_placed(
    w: &mut BattleWorld,
    data: Arc<UnitData>,
    name: String,
    side: i32,
    x: i32,
    y: i32,
    level: i32,
    lane: i32,
    wait_ms: i32,
) -> EntityRef {
    let me = EntityRef(u32::try_from(w.slots.len()).expect("arena below u32::MAX"));
    let view = super::create_view(w.tile_map, &data, name, side, x, y);
    let mut entity =
        world_entity::construct(w, me, data.clone(), view, super::targeting_config(&data), level);
    if !data.unmodelled_columns.is_empty() {
        crate::refuse!(
            "{} sets columns the battle does not model: [{}]",
            data.name,
            data.unmodelled_columns.join(", ")
        );
    }
    let client_17_456 = w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()));
    super::refuse_attack(&data, client_17_456);
    character_spawns::character_made(w);
    entity.view.beside_building_query = true;
    entity.targeting.movement_component_active = data.has_movement_component();
    let ability = data.ability.as_ref();
    let movement_config = MovementConfig::for_ground_unit_pausing(data.stop_movement_after_ms, data.wait_ms)
        .with_flight(data.flying_height, data.fly_direct_paths)
        .with_charge(data.charge_range)
        .with_jump(data.jump_enabled, data.jump_height)
        .with_dash_constant_time(data.dash_constant_time_ms)
        .with_spawn_pathfind_speed(data.spawn_pathfind_speed)
        .with_ingame_pathfind_speed(data.ingame_pathfind_speed)
        .with_enters_water_while_spawn_pathfinding(data.spawn_pathfind_morph.is_some())
        .with_hovering(data.hovering);
    let state_config = StateVisitConfig::for_ground_unit(data.deploy_time_ms)
        .with_dash(data.dash_landing_time_ms, data.dash_immune_to_damage_time_ms)
        .with_spawn_pathfind_morph(data.spawn_pathfind_morph.is_some())
        .with_ingame_pathfind_arrival(data.ingame_pathfind_stop_deploys)
        .with_hides_when_not_attacking(data.hides_when_not_attacking)
        .with_ability(ability.map_or(0, |a| a.game_tags_while_ability_active));
    let unit = GridUnitState {
        entity: me,
        movement: MovementState::for_side(side, x, y),
        targeting: entity.targeting.clone(),
        timers: StateTimers::default(),
        movement_config: movement_config.clone(),
        speed_config: super::speed_config(&data),
        state_config,
        selection: entity.selection.clone(),
        view: me,
    };
    let mut setter = GridStateSetter::new(me, data.deploy_time_ms, Some(movement_config));
    setter.targeting_switched_on = true;
    setter.charge_range_from_modifiers = true;
    setter.dash_exit = data.dash_count >= 1;
    if let Some(a) = ability {
        setter.casting = Some(Casting {
            effect: true,
            ..Casting::with_state_duration(a.cast_time_ms, a.trigger_delay_ms, false, a.ability_state_duration_ms)
        });
    }
    setter.tail_gate = true;
    setter.ingame_pathfind_exit_gate = ability.is_some_and(|a| a.switch_lanes);
    setter.following = true;
    entity.target_view.acceptance = Acceptance::Host;
    let mut c = CharacterEntity {
        entity,
        unit: Some(unit),
        setter,
        state_calls: Vec::new(),
        speed_budget: 0,
        start_on_admission: false,
        group: Vec::new(),
        group_source: None,
        chained: false,
        chain_previous: None,
        chain_next: None,
        spawn_timer: data.spawn_start_time_ms,
        collector_timer_ms: 0,
        spawn_wave_made: 0,
        spawn_row_turn: 0,
        spawns_left: data.spawn_limit,
        destroyed_at_limit: false,
        parent: None,
        attach_angle: 0,
        riders: Vec::new(),
        released: false,
        charged: false,
        not_attacking_timer_ms: 0,
        kamikaze_hit_ended: false,
        clone: false,
        souls: 0,
        undelivered_cost: 0,
        group_delivery_pending: false,
        deploy_index: -1,
        starting_attack_row: None,
        target_queue: Vec::new(),
        charge_action_row: None,
        morphed: false,
        morphed_into: None,
        state_queries: None,
        state_queries_movement: false,
        state_queries_deploy_step_ms: 0,
    };
    if data.untargetable_when_spawned {
        c.start_spawn_immunity();
    }
    let unit = c.unit.as_mut().expect("just built");
    if data.charge_range != 0 {
        unit.movement.charge_progress = 0;
    }
    let view = &mut c.entity.view;
    if lane >= 0 {
        view.lane = lane;
    }
    if wait_ms >= 0 {
        view.state = states::WAITING_TO_DEPLOY;
        view.deploy_countdown = 0;
        view.delay = wait_ms;
        view.movement_active = false;
    }
    if data.building && wait_ms >= 0 {
        panic!("{} is a building, whose wait to deploy is not modelled", data.name);
    }
    c.entity.selection.outcome.route_preparer = true;
    attach_components(&mut c.entity.base, &data, c.entity.hit_points.is_some());
    if wait_ms >= 0 && client_17_456 {
        // libg setState(0xb) 0x12a4c58: a Touchdown runner that waited plans no route until it moves.
        c.entity.base.set_active(TARGETING_SLOT, false);
    }
    w.slots.push(Slot::Character(Box::new(c)));
    if data.starting_buff.is_some() {
        w.starting_buff(me);
    }
    w.apply_global_buff(me);
    not_attacking::start_not_attacking(w, me);
    me
}

fn attach_components(base: &mut BattleEntity, data: &UnitData, hit_points: bool) {
    base.attach(TARGETING_SLOT);
    if data.has_movement_component() {
        base.attach(MOVEMENT_SLOT);
    }
    if hit_points {
        base.attach(HIT_POINTS_SLOT);
    }
}

pub fn spawned(w: &mut BattleWorld, data: Arc<UnitData>, name: String, side: i32, x: i32, y: i32, level: i32) -> EntityRef {
    spawned_in_lane(w, data, name, side, x, y, level, -1)
}

#[allow(clippy::too_many_arguments)]
pub fn spawned_in_lane(
    w: &mut BattleWorld,
    data: Arc<UnitData>,
    name: String,
    side: i32,
    x: i32,
    y: i32,
    level: i32,
    lane: i32,
) -> EntityRef {
    // 17.456: a carrier's riders come only from its DEPLOYING entry, as libg's setState(4) makes them (0x12a4c58).
    let libg = w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()));
    if data.spawn_attach && !libg {
        crate::refuse!(
            "{} is spawned and would make its riders as it deploys, which is not held",
            data.name
        );
    }
    made(w, data, name, side, x, y, level, lane)
}

pub fn cloned(w: &mut BattleWorld, data: Arc<UnitData>, name: String, side: i32, x: i32, y: i32, level: i32) -> EntityRef {
    made(w, data, name, side, x, y, level, -1)
}

#[allow(clippy::too_many_arguments)]
fn made(
    w: &mut BattleWorld,
    data: Arc<UnitData>,
    name: String,
    side: i32,
    x: i32,
    y: i32,
    level: i32,
    lane: i32,
) -> EntityRef {
    let speed = data.speed;
    let child = construct_placed(w, data, name, side, x, y, level, lane, -1);
    let view = &mut w.ch_mut(child).entity.view;
    view.state = if speed >= 1 { states::MOVING } else { states::STANDING };
    view.deploy_countdown = 0;
    child
}
