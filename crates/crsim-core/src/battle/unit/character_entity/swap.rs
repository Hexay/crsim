//! Starting action, row swap, taunt and the run tests.
//! split: swap/refusals.rs holds refuseSwap and refuseAttack.

mod refusals;

pub use refusals::*;

use crate::battle::action::action_holder::{self, OWN_DELAY, holder_mut};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::defaults;
use crate::battle::data::client_17_456;
use crate::battle::data::failure::{Built, Failure};
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::champion_controller;
use crate::battle::unit::ground_to_air_run;
use crate::battle::unit::taunt_run::TauntRun;
use crate::battle::unit::tower_entity;
use crate::battle::unit::world_entity;
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::state::state_visit_config::StateVisitConfig;
use crate::pathfinding::target::reference_validator::MODE_RECHECK;

use super::{CharacterEntity, MOVEMENT_SLOT, TARGETING_SLOT, unit_mut, unit_ref};

impl CharacterEntity {
    pub(crate) fn pathfinding(&self) -> bool {
        let state = self.entity.view.state;
        state == states::SPAWN_PATHFIND || state == states::INGAME_PATHFIND
    }
}

fn built<T>(result: Built<T>) -> T {
    match result {
        Ok(value) => value,
        Err(Failure::Unsupported(refusal)) => std::panic::panic_any(refusal),
        Err(other) => panic!("{other}"),
    }
}

/// The action row `row` built against this unit's binding, adopted into the world.
fn build_row(w: &mut BattleWorld, me: EntityRef, row: &str) -> ActionRef {
    let rows = w.actions.clone().expect("the battle's action rows");
    let tree = built(rows.build(row, &w.binding(me)));
    w.adopt(tree)
}

pub fn starting_action(w: &mut BattleWorld, me: EntityRef) {
    let row = w.ch(me).entity.data.on_starting_action.clone().expect("a starting action");
    let starting = build_row(w, me, &row);
    holder_mut(w, me);
    action_holder::schedule_caused(w, me, starting, OWN_DELAY, false, Some(me));
}

pub fn change_data(w: &mut BattleWorld, me: EntityRef, row_name: &str, reset_target: bool) {
    let next = built(w.records().unit(row_name));
    refuse_swap(w, me, &next);
    let slot = following_slot(w, me);
    let c = w.ch(me);
    let targeting_on = c.entity.base.is_active(TARGETING_SLOT);
    let target = if targeting_on { c.entity.targeting.reference } else { None };
    let data = &c.entity.data;
    let becomes_building = !data.building && next.building;
    let starts_lifetime = data.life_time_ms == 0 && next.life_time_ms > 0;
    let ends_lifetime = data.life_time_ms > 0 && next.life_time_ms == 0;
    let builds_movement = !c.entity.has_movement_component() && next.has_movement_component();
    world_entity::swap_row(w, me, next.clone());
    let e = &mut w.ch_mut(me).entity;
    if ends_lifetime {
        e.hit_points.as_mut().expect("a lifetime's hit points").end_decay();
    }
    if builds_movement {
        e.base.attach(MOVEMENT_SLOT);
        e.view.movement_component = true;
        e.view.movement_active = true;
        e.targeting.movement_component_active = true;
    }
    if starts_lifetime && !becomes_building {
        let hp = e.hit_points.as_mut().expect("a lifetime's hit points");
        hp.decay_step = HitPoints::decay_step(hp.maximum, next.life_time_ms);
    }
    if becomes_building {
        let hp = e.hit_points.as_mut().expect("a building's hit points");
        hp.decay_step = HitPoints::decay_step(hp.maximum, next.life_time_ms);
        e.base.detach(MOVEMENT_SLOT);
        e.targeting.movement_component_active = false;
        e.view.movement_component = false;
        e.view.movement_active = false;
        e.view.building = true;
        e.view.occludes = true;
    }
    if targeting_on {
        e.targeting.reference = None;
        e.targeting.kept_by_pending_damage_check = false;
    }
    let swapped = super::targeting_config(&next);
    e.targeting.config = swapped.clone();
    e.target_view.config = Some(swapped);
    e.view.collision_radius = next.collision_radius;
    e.view.mass = next.mass;
    e.view.occluder = next.occluder;
    if slot != 0 {
        let king = w.king_tower(w.ch(me).entity.side()).expect("the king the slot is on");
        let mut ctl = tower_entity::champion_slot(w, king, slot).expect("the following slot").clone();
        champion_controller::data_changed(w, &mut ctl, me);
        *tower_entity::champion_slot_mut(w, king, slot).expect("the following slot") = ctl;
    }
    let libg = w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()));
    let movement_config = unit_ref(w, me)
        .movement_config
        .with_charge(next.charge_range)
        .with_jump(next.jump_enabled, next.jump_height);
    // libg's movement reads DashConstantTime off the live row (getter 0x10bb0f8).
    let movement_config =
        if libg { movement_config.with_dash_constant_time(next.dash_constant_time_ms) } else { movement_config };
    w.ch_mut(me).setter.movement_config = Some(movement_config.clone());
    let state_config = StateVisitConfig::for_ground_unit(next.deploy_time_ms);
    // libg's visit reads the dash columns off the swapped row.
    let state_config = if libg {
        state_config.with_dash(next.dash_landing_time_ms, next.dash_immune_to_damage_time_ms)
    } else {
        state_config
    };
    let unit = unit_mut(w, me);
    unit.movement_config = movement_config;
    unit.speed_config = super::speed_config(&next);
    unit.state_config = state_config;
    if let Some(target) = target {
        keep_or_drop(w, me, target, reset_target);
    }
}

/// The tail of changeData (:1583-1590): a kept target stored again through the setter.
fn keep_or_drop(w: &mut BattleWorld, me: EntityRef, target: EntityRef, reset_target: bool) {
    let kept = (!reset_target && super::selection_validate(w, me, Some(target), MODE_RECHECK)).then_some(target);
    super::selection_set_reference(w, me, kept, false, false, false);
}

pub fn taunt(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    instigator: Option<EntityRef>,
    forced: Option<EntityRef>,
    phase: i32,
) -> ActionInstance {
    let riders = w.ch(me).riders.clone();
    let mut refused = None;
    // libg's perform (0x11c7a6c) adds a run to each rider's holder with no look for one it lists (0x129de48).
    if w.ch(me).pathfinding() || riders.iter().any(|&r| w.ch(r).pathfinding()) {
        refused = Some("a pathfinding unit, which");
    } else if !client_17_456::plays(w.records().tables().version()) && riders.iter().any(|&r| lists_run_of(w, r, action)) {
        refused = Some("a rider that lists a run of it already, which");
    } else if !forced.is_some_and(|f| w.as_we(f).is_some()) {
        refused = Some("an object not in the battle, which");
    }
    let name = w.tree(action.tree).get(action.id).name().to_string();
    if let Some(refused) = refused {
        crate::refuse!("{} taunts {} onto {} is not modelled", name, w.ch(me).entity.name(), refused);
    }
    let onto = forced.expect("tested above");
    let (id, onto_id) = (w.base_id(me), w.base_id(onto));
    let instigator_id = w.base_id(instigator.expect("a taunt's instigator"));
    w.events.taunt_performed(w.tick, id, &name, phase, instigator_id, onto_id);
    let run = TauntRun::started(w, action, me, onto);
    for rider in riders {
        let ridden = TauntRun::started(w, action, rider, onto);
        let tree = w.tree(action.tree);
        holder_mut(w, rider).list(ridden, defaults::tags(&tree, action.id));
    }
    run
}

fn lists_run_of(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> bool {
    let name = w.tree(action.tree).get(action.id).name().to_string();
    let running: Vec<(bool, ActionRef)> =
        holder_mut(w, me).running.iter().map(|i| (i.finished, i.action)).collect();
    for (finished, run) in running {
        if !finished && w.tree(run.tree).get(run.id).name() == name {
            return true;
        }
    }
    false
}

/// The king's slot number (1 or 2), 0 for none.
/// `&mut` because `kingTower` remembers the king.
pub fn following_slot(w: &mut BattleWorld, me: EntityRef) -> i32 {
    let side = w.ch(me).entity.side();
    let Some(king) = w.king_tower(side) else {
        return 0;
    };
    for n in 1..=2 {
        if let Some(slot) = tower_entity::champion_slot(w, king, n)
            && champion_controller::follows(w, slot, me)
        {
            return n;
        }
    }
    0
}

/// The phases of the unit's running GroundToAirRuns.
fn ground_to_air_phases(w: &mut BattleWorld, me: EntityRef) -> Vec<i32> {
    holder_mut(w, me)
        .running
        .iter()
        .filter_map(|i| match &i.run {
            Run::GroundToAirRun(run) => Some(run.phase),
            _ => None,
        })
        .collect()
}

fn lifted_by_run(w: &mut BattleWorld, me: EntityRef) -> bool {
    ground_to_air_phases(w, me)
        .into_iter()
        .any(|p| p == ground_to_air_run::CLIMBING || p == ground_to_air_run::HELD)
}

fn landed_by_run(w: &mut BattleWorld, me: EntityRef) -> bool {
    ground_to_air_phases(w, me).into_iter().any(|p| p == ground_to_air_run::DESCENDING)
}

pub fn starting_attack(w: &mut BattleWorld, me: EntityRef) {
    let starting = match w.ch(me).starting_attack_row {
        Some(row) => row,
        None => {
            let row = w.ch(me).entity.data.on_starting_attack_action.clone().expect("the column");
            let built = build_row(w, me, &row);
            w.ch_mut(me).starting_attack_row = Some(built);
            built
        }
    };
    holder_mut(w, me);
    action_holder::schedule_caused(w, me, starting, OWN_DELAY, false, Some(me));
}
