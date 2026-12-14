//! What a spawn action asks of the entity it runs on. A host is an `EntityRef`; each method is a
//! fn matching the host's slot and calling its class's fn of the same name (`world_entity::`,
//! `character_entity::`, `area_effect_entity::`, `action_owner_entity::`, `projectile_entity::`).
//! The default bodies are the `*_default` fns. Split: spawn_host/object.rs holds the
//! SpawnObject half and `SpawnHostView`.

mod object;

pub use object::*;

use std::sync::Arc;

use super::spawn_arguments::SpawnArguments;
use crate::battle::action::action_context::ContextRef;
use crate::battle::action::functions::IntSupplier;
use crate::battle::data::client_17_456;
use crate::battle::projectile::projectile_entity;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_spawns::{self, BuildingPlacement};
use crate::battle::unit::unit_data::UnitData;
use crate::battle::unit::{
    action_owner_entity, area_effect_entity, character_entity, world_entity,
};
use crate::pathfinding::grid_entities::EntityRef;

pub const UNMODELLED_CAST_ID: i32 = i32::MIN;

pub fn cast_id(w: &BattleWorld, host: EntityRef) -> i32 {
    match w.slot(host) {
        Slot::Tower(t) => t.entity.cast_id,
        Slot::Character(c) => c.entity.cast_id,
        Slot::AreaEffect(a) => a.cast_id,
        Slot::Projectile(p) => p.cast_id,
        Slot::ActionOwner(_) => UNMODELLED_CAST_ID,
    }
}

pub fn name(w: &BattleWorld, host: EntityRef) -> String {
    match w.slot(host) {
        Slot::Tower(t) => t.entity.name().to_owned(),
        Slot::Character(c) => c.entity.name().to_owned(),
        // The name is unset until setName and renders as "null" then.
        Slot::AreaEffect(a) => a.name.clone().unwrap_or_else(|| "null".to_owned()),
        Slot::ActionOwner(o) => o.name.clone(),
        Slot::Projectile(p) => p.name(),
    }
}

pub fn action_holder(w: &mut BattleWorld, host: EntityRef) -> EntityRef {
    match w.slot(host) {
        Slot::Tower(_) | Slot::Character(_) => world_entity::action_holder(w, host),
        Slot::AreaEffect(_) | Slot::ActionOwner(_) => host,
        Slot::Projectile(_) => projectile_entity::action_holder(w, host),
    }
}

pub fn spawn_characters(
    w: &mut BattleWorld,
    host: EntityRef,
    arguments: &SpawnArguments,
) -> Vec<EntityRef> {
    match w.slot(host) {
        Slot::Tower(_) | Slot::Character(_) => world_entity::spawn_characters(w, host, arguments),
        Slot::AreaEffect(_) => area_effect_entity::spawn_characters(w, host, arguments),
        Slot::ActionOwner(_) => action_owner_entity::spawn_characters(w, host, arguments),
        Slot::Projectile(_) => projectile_entity::spawn_characters(w, host, arguments),
    }
}

pub fn link_into_group(w: &mut BattleWorld, host: EntityRef, child: EntityRef) {
    match w.slot(host) {
        Slot::Character(_) => character_entity::link_into_group(w, host, child),
        _ => link_into_group_default(w, host, child),
    }
}

pub fn link_into_group_default(w: &mut BattleWorld, host: EntityRef, _child: EntityRef) {
    crate::refuse!("{} keeps no group", name(w, host))
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_area_effect(
    w: &mut BattleWorld,
    host: EntityRef,
    action: &str,
    area_effect: &str,
    source: EntityRef,
    offset_x: i32,
    offset_y: i32,
    phase: i32,
    enemy: bool,
) {
    match w.slot(host) {
        Slot::Tower(_) | Slot::Character(_) => world_entity::spawn_area_effect(
            w,
            host,
            action,
            area_effect,
            source,
            offset_x,
            offset_y,
            phase,
            enemy,
        ),
        Slot::AreaEffect(_) => area_effect_entity::spawn_area_effect(
            w,
            host,
            action,
            area_effect,
            source,
            offset_x,
            offset_y,
            phase,
            enemy,
        ),
        Slot::Projectile(_) => projectile_entity::spawn_area_effect(
            w,
            host,
            action,
            area_effect,
            source,
            offset_x,
            offset_y,
            phase,
            enemy,
        ),
        Slot::ActionOwner(_) => crate::refuse!("{} cannot spawn an area effect", name(w, host)),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_area_effect_at(
    w: &mut BattleWorld,
    host: EntityRef,
    action: &str,
    area_effect: &str,
    source: EntityRef,
    x: Option<i32>,
    y: Option<i32>,
    offset_x: i32,
    offset_y: i32,
    on_spawned: Option<&str>,
    context: Option<ContextRef>,
    phase: i32,
    enemy: bool,
) {
    match w.slot(host) {
        Slot::Tower(_) | Slot::Character(_) => world_entity::spawn_area_effect_at(
            w,
            host,
            action,
            area_effect,
            source,
            x,
            y,
            offset_x,
            offset_y,
            on_spawned,
            context,
            phase,
            enemy,
        ),
        // A location row's expressions on an area effect are not traced: those keep refusing.
        Slot::AreaEffect(_) if x.is_none() && y.is_none() && client_17_456::plays(w.records().tables().version()) => {
            area_effect_entity::spawn_area_effect_at(
                w,
                host,
                action,
                area_effect,
                source,
                offset_x,
                offset_y,
                on_spawned,
                context,
                phase,
                enemy,
            )
        }
        _ => crate::refuse!(
            "{} cannot spawn an area effect to a location or with an action on it",
            name(w, host)
        ),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_projectile(
    w: &mut BattleWorld,
    host: EntityRef,
    action: &str,
    projectile: &str,
    start_height: i32,
    aim_x: Option<&IntSupplier>,
    aim_y: Option<&IntSupplier>,
    spawn_class: bool,
    from_context: bool,
    target_id: Option<i32>,
    start_offset: i32,
    phase: i32,
    start: [Option<i32>; 2],
) {
    match w.slot(host) {
        Slot::Tower(_) | Slot::Character(_) => world_entity::spawn_projectile(
            w,
            host,
            action,
            projectile,
            start_height,
            aim_x,
            aim_y,
            spawn_class,
            from_context,
            target_id,
            start_offset,
            phase,
            start,
        ),
        Slot::AreaEffect(_) => area_effect_entity::spawn_projectile(
            w,
            host,
            action,
            projectile,
            start_height,
            aim_x,
            aim_y,
            from_context,
            start_offset,
            phase,
            start,
        ),
        Slot::Projectile(_) if start.iter().all(Option::is_some) => projectile_entity::spawn_projectile(
            w,
            host,
            action,
            projectile,
            start_height,
            aim_x,
            aim_y,
            from_context,
            start_offset,
            phase,
            start,
        ),
        _ => crate::refuse!("{} cannot launch a projectile", name(w, host)),
    }
}

pub fn hand_over_champion(w: &mut BattleWorld, host: EntityRef, child: EntityRef) {
    match w.slot(host) {
        Slot::Tower(_) | Slot::Character(_) => world_entity::hand_over_champion(w, host, child),
        Slot::AreaEffect(_) => area_effect_entity::hand_over_champion(w, host, child),
        Slot::ActionOwner(_) => action_owner_entity::hand_over_champion(w, host, child),
        Slot::Projectile(_) => w.hand_over_champion(host, child),
    }
}

pub fn building_placement<'a>(
    w: &'a BattleWorld,
    host: EntityRef,
    child: &Arc<UnitData>,
) -> BuildingPlacement<'a> {
    match w.slot(host) {
        Slot::Tower(_) | Slot::Character(_) => world_entity::building_placement(w, host, child),
        Slot::Projectile(_) => character_spawns::building_placement_on_side(w, host, w.proj(host).side, child),
        _ => crate::refuse!("{} cannot place a building it spawns", name(w, host)),
    }
}

