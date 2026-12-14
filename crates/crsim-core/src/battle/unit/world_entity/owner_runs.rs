//! The first ActionOwner answers (resets, air and ground runs,
//! team filters, the troop-destroyed host, the clock, tags and the holder).

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner::name_of;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, defaults};
use crate::battle::action::functions::IntSupplier;
use crate::battle::unit::air_to_ground_run::{self, AirToGroundRun};
use crate::battle::unit::barb_re_roll_run::BarbReRollRun;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_entity::{self, TARGETING_SLOT};
use crate::battle::unit::entity_deaths::{self, DestroyedListener};
use crate::battle::unit::ground_to_air_run::GroundToAirRun;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::index::spatial_index::NEUTRAL_SIDE;

use super::{build_action, layer_hovering};

pub fn reset_target(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    if !w.we(me).base.has_component(TARGETING_SLOT) {
        return;
    }
    if w.as_ch(me).is_none() {
        crate::refuse!(
            "{} resets the target of {}, which is not modelled",
            name_of(w, action),
            w.we(me).name()
        );
    }
    w.ch_mut(me).reset_target_after_warp();
}

pub fn barb_barrel_re_roll(w: &mut BattleWorld, me: EntityRef, action: ActionRef, _phase: i32) -> ActionInstance {
    if w.as_ch(me).is_none_or(|unit| unit.clone) {
        crate::refuse!(
            "{} rerolls {}, not a character or a clone, not modelled",
            name_of(w, action),
            w.we(me).name()
        );
    }
    let run = BarbReRollRun::new(w, action, me);
    ActionInstance::new(w, action, Run::BarbReRollRun(Box::new(run)))
}

pub fn reset_path(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    if !w.we(me).has_movement_component() {
        return;
    }
    if w.as_ch(me).is_none() {
        crate::refuse!(
            "{} resets the path of {}, which is not modelled",
            name_of(w, action),
            w.we(me).name()
        );
    }
    w.ch_mut(me).reset_route();
}

pub fn air_to_ground(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    phase: i32,
    instigator: Option<EntityRef>,
) -> ActionInstance {
    // A rider is held like any unit (crafts RH1-RH2).
    let name = name_of(w, action);
    let tree = w.tree(action.tree);
    let Action::AirToGround(row) = tree.get(tree.resolve(action.id)) else {
        panic!("{name} is not an AirToGround");
    };
    if let Some(inst) = instigator
        && w.as_ch(me).is_some_and(|unit| unit.clone)
        && matches!(w.slot(inst), Slot::Character(_) | Slot::Tower(_))
        && defaults::singleton(&tree, action.id)
    {
        let listed: Vec<(ActionRef, Run)> = action_holder::holder(w, inst)
            .map(|h| h.running.iter().map(|i| (i.action, i.run.clone())).collect())
            .unwrap_or_default();
        for (listed_action, listed_run) in listed {
            if name_of(w, listed_action) == name {
                w.we_mut(me).start_layering();
                let Run::AirToGroundRun(from) = listed_run else {
                    panic!("{name}'s listed run is not an AirToGroundRun");
                };
                let copy = AirToGroundRun::new_from(w, action, me, &from);
                let (tick, id) = (w.tick(), w.base_id(me));
                w.events.air_to_ground_started(tick, id, &name, phase, copy.phase, copy.counter, copy.height);
                return ActionInstance::new(w, action, Run::AirToGroundRun(Box::new(copy)));
            }
        }
    }
    if w.we(me).data.hovering && !layer_hovering(w, me) {
        crate::refuse!(
            "{name} holds {}, a hovering unit a force tag already holds, which no reference holds",
            w.we(me).name()
        );
    }
    w.we_mut(me).start_layering();
    let run = AirToGroundRun::new(w, action, me);
    let (tick, id) = (w.tick(), w.base_id(me));
    w.events.air_to_ground_started(tick, id, &name, phase, run.phase, run.counter, run.height);
    if run.starts_on_the_ground()
        && let Some(on_ground) = row.on_ground
        && air_to_ground_run::landing_actions_run(w, action, me)
    {
        let holder = action_holder(w, me);
        action_holder::schedule_caused(w, holder, action.sibling(on_ground), OWN_DELAY, false, Some(holder));
    }
    ActionInstance::new(w, action, Run::AirToGroundRun(Box::new(run)))
}

pub fn ground_to_air(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) -> ActionInstance {
    let refused = match w.as_ch(me) {
        None => true,
        Some(unit) => {
            unit.entity.data.hovering || unit.clone || unit.parent.is_some() || !unit.riders.is_empty()
        }
    };
    let name = name_of(w, action);
    if refused {
        crate::refuse!(
            "{name} lifts {}, not a character, or a clone, a hovering unit, a rider or a carrier, which is not modelled",
            w.we(me).name()
        );
    }
    w.we_mut(me).start_layering();
    let run = GroundToAirRun::new(w, action, me);
    let (tick, id) = (w.tick(), w.base_id(me));
    w.events.ground_to_air_started(tick, id, &name, phase, run.phase, run.counter);
    ActionInstance::new(w, action, Run::GroundToAirRun(Box::new(run)))
}

/// The spatial index's team of the entity's view.
pub fn action_team(w: &BattleWorld, me: EntityRef) -> i32 {
    let side = w.we(me).view.side;
    if side == NEUTRAL_SIDE { 2 } else { side & 1 }
}

/// Every ActionOwner class is a SpawnHost, so the instigator passes as itself.
pub fn filtered_by_team(
    w: &mut BattleWorld,
    me: EntityRef,
    action: &str,
    instigator: Option<EntityRef>,
    same_team: bool,
    chosen: Option<&str>,
) {
    let (tick, id) = (w.tick(), w.base_id(me));
    let instigator = instigator.map(|i| w.base_id(i));
    w.events.filtered_by_team(tick, id, action, instigator, same_team, chosen);
}

pub fn instigator_gone(w: &mut BattleWorld, me: EntityRef, action: ActionRef, scheduled: Option<ActionRef>) {
    let (tick, id) = (w.tick(), w.base_id(me));
    let name = name_of(w, action);
    let scheduled = name_of(w, scheduled.expect("a scheduled action"));
    w.events.instigator_gone(tick, id, &name, &scheduled);
}

/// the anonymous host's methods are the `troop_destroyed_*` fns, `action` captured.
pub fn troop_destroyed_host(_w: &BattleWorld, me: EntityRef, _action: ActionRef) -> EntityRef {
    me
}

/// `listener` is the listening run's serial, listed on this entity's holder.
pub fn troop_destroyed_listen(w: &mut BattleWorld, me: EntityRef, action: ActionRef, listener: u32) {
    let name = name_of(w, action);
    entity_deaths::listen_for_destroyed(w, me, &name, DestroyedListener { owner: me, serial: listener });
}

pub fn troop_destroyed_unlisten(w: &mut BattleWorld, me: EntityRef, action: ActionRef, listener: u32) {
    let name = name_of(w, action);
    entity_deaths::unlisten_for_destroyed(w, me, &name, DestroyedListener { owner: me, serial: listener });
}

pub fn troop_destroyed_side(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).side()
}

pub fn troop_destroyed_team(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).side() & 1
}

pub fn troop_destroyed_row_name(w: &BattleWorld, me: EntityRef) -> String {
    w.we(me).data.name.clone()
}

pub fn action_clock(_w: &BattleWorld, _me: EntityRef, _action: ActionRef) -> IntSupplier {
    IntSupplier::WorldTick
}

pub fn action_tags(w: &BattleWorld, me: EntityRef) -> i64 {
    w.we(me).action_holder.as_ref().map_or(0, |h| h.tags())
}

pub fn row_tags(w: &mut BattleWorld, me: EntityRef) -> i64 {
    match w.slot(me) {
        Slot::Character(_) => character_entity::row_tags(w, me),
        _ => row_tags_base(w, me),
    }
}

pub fn row_tags_base(_w: &mut BattleWorld, _me: EntityRef) -> i64 {
    0
}

pub fn run_from_instigated(
    w: &mut BattleWorld,
    me: EntityRef,
    _action: ActionRef,
    action_to_execute: &str,
    instigated: EntityRef,
) {
    let built = build_action(w, me, action_to_execute);
    let holder = action_holder(w, me);
    action_holder::schedule_caused(w, holder, built, OWN_DELAY, false, Some(instigated));
}

/// Made on first use.
pub fn action_holder(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    action_holder::holder_mut(w, me);
    me
}
