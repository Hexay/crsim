//! The state line's hand-listed sections: `world` (a WorldEntity's buffs, selection, targeting and
//! hiding), `unit` (a CharacterEntity's ability, group, riders, movement and timers) and
//! `actions` (the made action holder's summary).

use std::collections::HashMap;

use serde_json::Value;

use crsim_core::battle::action::action_holder::ActionHolder;
use crsim_core::battle::action::action_ref::ActionRef;
use crsim_core::battle::unit::battle_world::BattleWorld;
use crsim_core::battle::unit::buff_component::{self, BuffComponent};
use crsim_core::battle::unit::world_entity;
use crsim_core::pathfinding::grid_entities::EntityRef;

use super::components::{buff_instance, movement, selection, targeting, timers};
use super::{obj, refs};

/// The `world` section.
pub fn world(w: &mut BattleWorld, e: EntityRef) -> Value {
    let spawn_rate = buff_component::spawn_rate(w, e);
    let hidden = world_entity::hidden(w, e);
    let underground = world_entity::underground(w, e);
    let we = w.we(e);
    obj! {
        "attackSequenceIndex" => we.attack_sequence_index(),
        "buffs" => buffs(w, &we.buffs, spawn_rate),
        "hidden" => hidden,
        "selection" => selection(w, &we.selection),
        "targeting" => targeting(w, &we.targeting),
        "underground" => underground,
    }
}

/// The `buffs` object; `spawnRate()` reads the entity's tags, so the caller asks it.
fn buffs(w: &BattleWorld, b: &BuffComponent, spawn_rate: i32) -> Value {
    let items: Vec<Value> = b.items.iter().map(|item| buff_instance(w, item)).collect();
    obj! {
        "crownTowerDamagePercent" => b.crown_tower_damage_percent(),
        "damagePercent" => b.damage_percent(),
        "ignoresPushBack" => b.ignores_push_back(),
        "invisibleCount" => b.invisible_count,
        "items" => items,
        "overrideChargeRange" => b.override_charge_range(),
        "overrideProjectile" => b.override_projectile(),
        "pulls" => b.pulls(),
        "speedPercents" => b.speed_percents(),
        "spawnRate" => spawn_rate,
        "tags" => b.tags(),
    }
}

/// The `unit` section.
pub fn character(w: &BattleWorld, e: EntityRef) -> Value {
    let c = w.ch(e);
    let mut out = obj! {
        "abilityPending" => c.ability_pending(),
        "abilityWarningCountdown" => c.ability_warning_countdown(),
        "group" => refs(w, &c.group),
        "invisible" => c.invisible(),
        "riders" => refs(w, &c.riders),
    };
    if let Some(unit) = &c.unit {
        let fields = out.as_object_mut().expect("an object");
        fields.insert("movement".into(), movement(&unit.movement));
        fields.insert("timers".into(), timers(w, &unit.timers));
    }
    out
}

/// The `actions` section over `madeActionHolder()`; `action` is the action's class name.
pub fn actions(w: &BattleWorld, holder: Option<&ActionHolder>, classes: &mut HashMap<ActionRef, String>) -> Value {
    let Some(h) = holder else {
        return Value::Null;
    };
    let running: Vec<Value> = h
        .running
        .iter()
        .map(|i| {
            obj! {
                "action" => class_name(w, i.action, classes),
                "finished" => i.finished,
                "tags" => i.tags,
            }
        })
        .collect();
    obj! {
        "lastTick" => h.last_tick,
        "passPhase" => h.pass_phase,
        "queued" => h.queued().len(),
        "running" => running,
        "tags" => h.tags(),
    }
}

/// The `$class` each action's serde form carries (the simple class name), looked up once per action.
fn class_name(w: &BattleWorld, action: ActionRef, classes: &mut HashMap<ActionRef, String>) -> String {
    classes
        .entry(action)
        .or_insert_with(|| {
            let tree = w.tree(action.tree);
            let form = serde_json::to_value(tree.get(action.id)).expect("an action serializes");
            form.get("$class").and_then(Value::as_str).expect("an action names its $class").to_owned()
        })
        .clone()
}
