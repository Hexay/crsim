//! Marking a clone, its level, whether it may be cloned and
//! the clone's row.

use std::sync::Arc;

use crate::battle::action::action_holder::holder_mut;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::data::client_17_456;
use crate::battle::data::failure::{Built, Failure};
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity::CLONE_PRESERVE_SHIELD;
use crate::battle::unit::unit_data::UnitData;
use crate::battle::unit::world_entity;
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::grid_entities::EntityRef;

/// A record lookup inside a step: its UnsupportedOperation failure is a refusal.
fn built<T>(result: Built<T>) -> T {
    match result {
        Ok(value) => value,
        Err(Failure::Unsupported(refusal)) => std::panic::panic_any(refusal),
        Err(other) => panic!("{other}"),
    }
}

fn lands_as_the_originals(w: &BattleWorld, _me: EntityRef, shot: &ProjectileData) -> bool {
    if shot.spawn_character.is_some()
        || shot.deflected_character_spawn.is_some()
        || shot.spawn_projectile.is_some()
        || shot.on_starting_action.is_some()
        || shot.on_hit_target_action.is_some()
        || shot.on_target_reached_action.is_some()
        || shot.action_on_deflector.is_some()
        || shot.custom_deflect_action.is_some()
    {
        return false;
    }
    match &shot.spawn_area_effect_object {
        None => true,
        Some(area) => built(w.records().area_effect(area)).spawn_character.is_none(),
    }
}

pub fn mark_clone(w: &mut BattleWorld, me: EntityRef, original: Option<EntityRef>) {
    let data = Arc::clone(&w.ch(me).entity.data);
    let mut refused = None;
    if data.building && w.ch(me).entity.hit_points.is_some() {
        refused = Some("a building with hit points");
    } else if data.kamikaze
        && data.has_projectile()
        && !lands_as_the_originals(w, me, data.projectile.as_deref().expect("a projectile"))
    {
        refused = Some(
            "a unit whose hit destroys it and launches a projectile that spawns a character or a \
             projectile, makes an area effect that spawns a character, or runs an action",
        );
    }
    if let Some(refused) = refused {
        crate::refuse!(
            "{} would be a clone of {}, which is not modelled",
            w.ch(me).entity.name(),
            refused
        );
    }
    let original_shield_gone = original.is_some_and(|o| {
        w.we(o).hit_points.as_ref().is_some_and(|hp| hp.shield == 0)
    });
    let c = w.ch_mut(me);
    c.clone = true;
    c.entity.view.clone = true;
    let Some(hp) = c.entity.hit_points.as_mut() else {
        return;
    };
    hp.hit_points = 1;
    hp.maximum = 1;
    if original_shield_gone {
        hp.shield = 0;
        hp.shield_maximum = if hp.shield_maximum > 0 { 1 } else { 0 };
        return;
    }
    let kept = hp.shield != 0 && CLONE_PRESERVE_SHIELD;
    hp.shield = if kept { 1 } else { 0 };
    hp.shield_maximum = if kept { 1 } else { 0 };
}

pub fn change_level(w: &mut BattleWorld, me: EntityRef, packed: i32) {
    let clone = w.ch(me).clone;
    if clone
        && world_entity::effective_level(packed)
            > world_entity::effective_level(action_owner::action_packed_level(w, me))
    {
        crate::refuse!(
            "a clone's level rising, on {}, is not modelled: no recording holds it",
            w.ch(me).entity.name()
        );
    }
    let hp = w.ch(me).entity.hit_points.as_ref();
    let has_hp = hp.is_some();
    let shield_held = hp.is_some_and(|hp| hp.shield_maximum > 0);
    world_entity::change_level_base(w, me, packed);
    if !clone || !has_hp {
        return;
    }
    let e = &mut w.ch_mut(me).entity;
    let hp: &mut HitPoints = e.hit_points.as_mut().expect("the clone's hit points");
    hp.hit_points = if hp.hit_points > 0 { 1 } else { 0 };
    hp.maximum = if hp.maximum > 0 { 1 } else { 0 };
    let held = if shield_held { 1 } else { 0 };
    hp.shield = if hp.shield > 0 { hp.shield.min(held) } else { 0 };
    hp.shield_maximum = if hp.shield_maximum > 0 { hp.shield_maximum.min(held) } else { 0 };
    e.refresh_hit_points();
}

pub fn may_be_cloned(w: &mut BattleWorld, me: EntityRef, instigator: Option<EntityRef>) -> bool {
    let c = w.ch(me);
    let mut reason = None;
    if c.entity.data.ignore_clone {
        reason = Some("ignore clone");
    } else if !HitPoints::alive_of(c.entity.hit_points.as_ref()) {
        reason = Some("dead");
    } else if c.parent.is_some() {
        reason = Some("attached");
    }
    // 17.456: a unit's own ActionClone clones it with no area effect (craft MFD, Firecracker_crazy_2).
    let own_clone = w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()));
    let Some(cause) = instigator.filter(|&i| w.as_aoe(i).is_some()).or(own_clone.then_some(me)) else {
        crate::refuse!(
            "{} is cloned by something other than an area effect, which is not modelled",
            c.entity.name()
        );
    };
    if reason.is_none() && c.clone {
        crate::refuse!(
            "{} is a clone a Clone's action reaches, which the game clones again; that is not \
             modelled",
            c.entity.name()
        );
    }
    let mut cloned = vec![me];
    if c.entity.data.spawn_attach {
        cloned.extend(c.riders.iter().copied());
    }
    if let Some(reason) = reason {
        let (id, cause_id) = (w.base_id(me), w.base_id(cause));
        w.events.clone_refused(w.tick, id, reason, cause_id);
        return false;
    }
    for unit in cloned {
        if unit != me {
            let running: Vec<ActionRef> =
                holder_mut(w, unit).running.iter().map(|run| run.action).collect();
            for action in running {
                let tree = w.tree(action.tree);
                if matches!(tree.get(tree.resolve(action.id)), Action::AirToGround(_)) {
                    crate::refuse!(
                        "{} is cloned as a carrier's rider with an air-to-ground action running, \
                         which is not modelled",
                        w.ch(unit).entity.name()
                    );
                }
            }
        }
    }
    true
}

pub fn make_clone(w: &mut BattleWorld, me: EntityRef, instigator: Option<EntityRef>, action: ActionRef) {
    // 17.456: levelled by the cause context's source, a unit too.
    let level_from = instigator.filter(|&i| {
        w.as_aoe(i).is_some()
            || (crate::battle::data::client_17_456::plays(w.records().tables().version()) && w.as_we(i).is_some())
    });
    let instigator = instigator.filter(|&i| w.as_aoe(i).is_some());
    crate::battle::unit::character_spawns::make_clone(w, me, instigator, level_from, action);
}

pub fn clone_row(w: &BattleWorld, me: EntityRef) -> Arc<UnitData> {
    let row = &w.ch(me).entity.data;
    match &row.cloned_version {
        Some(version) => built(w.records().unit(version)),
        None => Arc::clone(row),
    }
}
