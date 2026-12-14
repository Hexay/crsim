//! The king's champion slots and its taunt.

use std::sync::Arc;

use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_run::Run;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::champion_controller::{self, ChampionController};
use crate::battle::unit::taunt_run::TauntRun;
use crate::battle::unit::unit_data::UnitData;
use crate::battle::unit::world_entity;
use crate::battle::unit::world_events::values;
use crate::pathfinding::grid_entities::EntityRef;

use super::SUMMONER_CHAMPION_ABILITY_ACTION;

pub fn make_champion_slots(w: &mut BattleWorld, me: EntityRef) {
    if !w.tower(me).data().king {
        panic!("{} is no king, which alone has champion slots", w.we(me).name());
    }
    let text = world_entity::thrown(w.records().global_text(SUMMONER_CHAMPION_ABILITY_ACTION));
    let row = world_entity::build_action(w, me, &text);
    action_holder::start(w, me, row);
    action_holder::start(w, me, row);
}

pub fn champion_ability(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> ActionInstance {
    if !w.tower(me).data().king {
        return action_owner::champion_ability_base(w, me, action)
            .expect("ActionOwner.championAbility refuses");
    }
    let free = if w.tower(me).champion_slots[0].is_none() { 0 } else { 1 };
    if w.tower(me).champion_slots[free].is_some() {
        panic!("{} makes a third champion slot", w.we(me).name());
    }
    let controller = ChampionController::new(me, action, free as i32 + 1);
    let instance = ActionInstance::new(w, action, Run::ChampionController(Box::new(controller)));
    w.tower_mut(me).champion_slots[free] = Some(instance.serial);
    instance
}

pub fn taunt(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    instigator: Option<EntityRef>,
    forced: Option<EntityRef>,
    phase: i32,
) -> ActionInstance {
    let Some(onto) = forced.filter(|&f| w.as_we(f).is_some()) else {
        crate::refuse!(
            "{} taunts {} onto an object not in the battle, which is not modelled",
            action_owner::name_of(w, action),
            w.we(me).name()
        );
    };
    let tick = w.tick();
    let (unit, onto_id) = (w.base_id(me), w.base_id(onto));
    let instigator_id = w.base_id(instigator.expect("a taunt with an instigator"));
    let name = action_owner::name_of(w, action);
    w.events.taunt_performed(tick, unit, &name, phase, instigator_id, onto_id);
    TauntRun::started(w, action, me, onto)
}

fn slot_serial(w: &BattleWorld, me: EntityRef, slot: i32) -> Option<u32> {
    w.tower(me).champion_slots[(slot - 1) as usize]
}

/// None also while the slot's own run is
/// out of its instance (a hook of the controller is running).
pub fn champion_slot(w: &BattleWorld, me: EntityRef, slot: i32) -> Option<&ChampionController> {
    let serial = slot_serial(w, me, slot)?;
    match &action_holder::holder(w, me)?.instance(serial)?.run {
        Run::ChampionController(c) => Some(c),
        _ => None,
    }
}

/// For a caller that changes the controller.
pub fn champion_slot_mut(w: &mut BattleWorld, me: EntityRef, slot: i32) -> Option<&mut ChampionController> {
    let serial = slot_serial(w, me, slot)?;
    match &mut action_holder::holder_mut(w, me).instance_mut(serial)?.run {
        Run::ChampionController(c) => Some(c),
        _ => None,
    }
}

/// Runs `f` on the slot's controller taken out of its instance, so `f` can read the world.
/// Gotcha: while `f` runs, `champion_slot(slot)` answers None.
fn with_slot<R>(
    w: &mut BattleWorld,
    me: EntityRef,
    slot: i32,
    f: impl FnOnce(&mut BattleWorld, &mut ChampionController) -> R,
) -> R {
    let serial = slot_serial(w, me, slot).expect("a made champion slot");
    let instance = action_holder::holder_mut(w, me).instance_mut(serial).expect("a listed champion slot");
    let mut run = std::mem::take(&mut instance.run);
    let Run::ChampionController(controller) = &mut run else {
        panic!("champion slot {slot} holds no controller");
    };
    let result = f(w, controller);
    action_holder::holder_mut(w, me).instance_mut(serial).expect("a listed champion slot").run = run;
    result
}

fn followed(w: &BattleWorld, me: EntityRef, slot: i32) -> Option<Arc<UnitData>> {
    champion_slot(w, me, slot).expect("a made champion slot").champion.clone()
}

pub fn champion_slot_of(w: &BattleWorld, me: EntityRef, champion: &UnitData) -> i32 {
    for slot in 1..=2 {
        if followed(w, me, slot).is_some_and(|f| f.name == champion.name) {
            return slot;
        }
    }
    0
}

/// The slot number, 0 for none.
pub fn champion_slot_following(w: &BattleWorld, me: EntityRef, champion: &str) -> i32 {
    for slot in 1..=2 {
        if followed(w, me, slot).is_some_and(|f| f.name == champion) {
            return slot;
        }
    }
    0
}

/// The slot number, 0 for none.
pub fn champion_spawned(w: &mut BattleWorld, me: EntityRef, unit: EntityRef) -> i32 {
    let row = w.ch(unit).entity.data.clone();
    let index = w.ch(unit).deploy_index;
    for slot in [1, 2] {
        if followed(w, me, slot).is_some_and(|f| f.name == row.name) {
            with_slot(w, me, slot, |_, c| c.follow_spawned(index));
            return slot;
        }
    }
    let first = champion_slot(w, me, 1).expect("a made champion slot");
    let second = champion_slot(w, me, 2).expect("a made champion slot");
    let take = if first.champion.is_none() {
        1
    } else if second.champion.is_none() {
        2
    } else if champion_controller::allows_reassignment(w, first) && second.deploy_index > first.deploy_index {
        1
    } else if champion_controller::allows_reassignment(w, second) && first.deploy_index > second.deploy_index {
        2
    } else {
        0
    };
    if take == 0 {
        return 0;
    }
    with_slot(w, me, take, |w, c| {
        champion_controller::assign(w, c, Some(row));
        c.follow_spawned(index);
    });
    take
}

/// Deck places the deck pass reads: a best-of side's first deck when its whole list is dealt (best_of.rs).
pub const DECK_PASS_SLOTS: usize = 8;

pub fn champion_deck_pass(w: &mut BattleWorld, me: EntityRef, deck_champions: &[Option<Arc<UnitData>>]) {
    with_slot(w, me, 1, |w, c| champion_controller::assign(w, c, None));
    with_slot(w, me, 2, |w, c| champion_controller::assign(w, c, None));
    let mut first = true;
    for index in (0..deck_champions.len().min(DECK_PASS_SLOTS)).rev() {
        let Some(champion) = &deck_champions[index] else {
            continue;
        };
        let slot = if first { 1 } else { 2 };
        with_slot(w, me, slot, |w, c| {
            champion_controller::assign(w, c, Some(champion.clone()));
            c.set_deck_index(index as i32);
        });
        let tick = w.tick();
        let rendered = values::champion_controller(w, champion_slot(w, me, slot).expect("a made champion slot"));
        w.events.champion_deck_pass(tick, rendered);
        if !first {
            break;
        }
        first = false;
    }
}

pub fn champion_card_played(
    w: &mut BattleWorld,
    me: EntityRef,
    side: i32,
    champion: Option<&Arc<UnitData>>,
    index: i32,
    play: &str,
) {
    for slot in 1..=2 {
        if champion_slot(w, me, slot).is_none() {
            continue;
        }
        let played = with_slot(w, me, slot, |w, c| {
            champion_controller::card_played(w, c, side, champion.cloned(), index)
        });
        if played {
            let tick = w.tick();
            let rendered = values::champion_controller(w, champion_slot(w, me, slot).expect("a made champion slot"));
            w.events.champion_followed(tick, rendered, play);
        }
    }
}
