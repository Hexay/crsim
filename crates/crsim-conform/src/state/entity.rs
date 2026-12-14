//! The state line's `self`: the entity's fields two levels deep, without those the line lists apart
//! (targeting, unit, selection, buffs, view, target view, hit points) and its data row. One renderer
//! per entity class; refs are `{"ref":id}`.

use serde_json::Value;

use crsim_core::battle::unit::battle_world::{BattleWorld, Slot};
use crsim_core::battle::unit::world_entity::{self, WorldEntity};
use crsim_core::pathfinding::grid_entities::EntityRef;

use super::{obj, opt_ref};

pub fn bean(w: &mut BattleWorld, e: EntityRef) -> Value {
    match w.slot(e) {
        Slot::Tower(_) => tower(w, e),
        Slot::Character(_) => character(w, e),
        Slot::Projectile(_) => projectile(w, e),
        Slot::AreaEffect(_) => area_effect(w, e),
        Slot::ActionOwner(_) => action_owner(w, e),
    }
}

/// WorldEntity's getters (BattleEntity's getId/getKind included); `removable` is the override's.
fn world_entity(we: &WorldEntity, removable: bool) -> Value {
    obj! {
        "attackCount" => we.attack_count,
        "character" => we.is_character(),
        "damage" => we.damage,
        "hitCounter" => we.hit_counter,
        "id" => we.base.id(),
        "kind" => we.base.kind(),
        "left" => we.left,
        "packedLevel" => we.packed_level,
        "removable" => removable,
    }
}

fn extend(mut base: Value, more: Value) -> Value {
    let fields = base.as_object_mut().expect("an object");
    if let Value::Object(more) = more {
        fields.extend(more);
    }
    base
}

fn tower(w: &mut BattleWorld, e: EntityRef) -> Value {
    let t = w.tower(e);
    let more = obj! {
        "holdingFire" => t.holding_fire,
        "inactive" => t.is_inactive(),
    };
    extend(world_entity(&t.entity, t.is_removable()), more)
}

fn character(w: &mut BattleWorld, e: EntityRef) -> Value {
    let removable = world_entity::is_removable(w, e);
    let c = w.ch(e);
    let more = obj! {
        "clone" => c.clone,
        "deployIndex" => c.deploy_index,
        "kamikazeHitEnded" => c.kamikaze_hit_ended,
        "notAttackingTimerMs" => c.not_attacking_timer_ms,
        "parent" => opt_ref(w, c.parent),
        "souls" => c.souls,
        "spawnImmune" => c.is_spawn_immune(),
        "speedBudget" => c.speed_budget,
        "undeliveredCost" => c.undelivered_cost,
    };
    extend(world_entity(&c.entity, removable), more)
}

fn projectile(w: &BattleWorld, e: EntityRef) -> Value {
    let p = w.proj(e);
    // getChain/getGroup are beans one level down: their getters at depth 0.
    let chain = p.chain.map_or(Value::Null, |c| {
        let chain = &w.projectile_chains[c.0 as usize];
        obj! {
            "hitIds" => chain.hit_ids.clone(),
            "radius" => chain.radius,
            "ringPoints" => chain.ring_points,
            "x" => chain.x,
            "y" => chain.y,
        }
    });
    let group = p.group.map_or(Value::Null, |_| obj! {});
    obj! {
        "aimX" => p.aim_x,
        "aimY" => p.aim_y,
        "aimZ" => p.aim_z,
        "areaLauncher" => opt_ref(w, p.area_launcher),
        "areaTarget" => opt_ref(w, p.area_target),
        "chain" => chain,
        "chainedHits" => p.chained_hits,
        "character" => p.is_character(),
        "clone" => p.clone,
        "deflections" => p.deflections,
        "delayMs" => p.delay_ms,
        "deployIndex" => p.deploy_index,
        "facing" => p.facing,
        "group" => group,
        "groupId" => p.group_id,
        "grouped" => p.group.is_some(),
        "hitIds" => p.hit_ids.clone(),
        "homingTarget" => opt_ref(w, p.homing_target),
        "homingTimeMs" => p.homing_time_ms,
        "hooked" => p.hooked,
        "id" => p.base.id(),
        "kind" => p.base.kind(),
        "owner" => opt_ref(w, p.owner),
        "ownerId" => p.owner_id,
        "packedLevel" => p.packed_level,
        "pendingRegistered" => p.pending_registered,
        "pingpongDistance" => p.pingpong_distance,
        "pingpongStepMs" => p.pingpong_step_ms,
        "pingpongTimeMs" => p.pingpong_time_ms,
        "released" => p.released,
        "removable" => p.released,
        "ringX" => p.ring_x,
        "ringY" => p.ring_y,
        "root" => opt_ref(w, p.root),
        "side" => p.side,
        "spawnChain" => p.spawn_chain,
        "speedOverride" => p.speed_override,
        "startX" => p.start_x,
        "startY" => p.start_y,
        "startZ" => p.start_z,
        "target" => opt_ref(w, p.target),
        "targetHeldInFlight" => p.target_held_in_flight,
        "x" => p.x,
        "y" => p.y,
        "z" => p.z,
    }
}

fn area_effect(w: &BattleWorld, e: EntityRef) -> Value {
    let a = w.aoe(e);
    obj! {
        "character" => a.is_character(),
        "clone" => a.clone,
        "countdown" => a.countdown,
        "follow" => opt_ref(w, a.follow),
        "id" => a.base.id(),
        "kind" => a.base.kind(),
        "lifetimeOverride" => a.lifetime_override,
        "packedLevel" => a.packed_level,
        "parent" => opt_ref(w, a.parent),
        "removable" => a.is_removable(),
        "x" => a.x,
        "y" => a.y,
    }
}

fn action_owner(w: &BattleWorld, e: EntityRef) -> Value {
    let a = w.aoo(e);
    obj! {
        "character" => a.is_character(),
        "id" => a.base.id(),
        "kind" => a.base.kind(),
        "removable" => a.is_removable(),
    }
}
