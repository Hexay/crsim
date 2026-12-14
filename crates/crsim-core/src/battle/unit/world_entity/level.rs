//! The level and row changes an action asks for, and the taunt
//! dispatch.

use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner::name_of;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_entity;
use crate::battle::unit::tower_entity;
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::grid_entities::EntityRef;

use super::{damage_at, effective_level, shield_at, shield_maximum_taken};

pub fn change_level(w: &mut BattleWorld, me: EntityRef, packed: i32) {
    match w.slot(me) {
        Slot::Character(_) => character_entity::change_level(w, me, packed),
        _ => change_level_base(w, me, packed),
    }
}

pub fn change_level_base(w: &mut BattleWorld, me: EntityRef, packed: i32) {
    let e = w.we_mut(me);
    let delta = effective_level(packed) - effective_level(e.packed_level);
    if delta == 0 {
        return;
    }
    if e.data.summoner_tower {
        crate::refuse!("changing the level of {}, a princess-slot tower, is not established", e.name());
    }
    e.packed_level = packed_level::pack(packed, &e.data.rarity);
    e.target_view.pending_damage_key = e.packed_level;
    e.damage = damage_at(&ScalingGlobals::standard(), &e.data, e.packed_level);
    let data = e.data.clone();
    let packed_level = e.packed_level;
    let Some(hp) = e.hit_points.as_mut() else {
        return;
    };
    let old_maximum = hp.maximum;
    let maximum = level_scaling::hitpoints(
        &ScalingGlobals::standard(),
        data.hitpoints,
        packed_level,
        Some(&data.rarity),
        data.king,
        data.summoner_tower,
    );
    hp.maximum = maximum;
    hp.set_team_pool(0, maximum);
    hp.set_team_pool(1, maximum);
    hp.decay_step = HitPoints::decay_step(maximum, data.life_time_ms);
    // libg 0x12fe3d0 multiplies in 32 bits and wraps.
    let share = hp.hit_points.wrapping_mul(100_000) / old_maximum;
    let rescaled = maximum.wrapping_mul(share) / 100_000;
    hp.hit_points = (if delta >= 1 { hp.hit_points } else { 1 }).max(rescaled);
    let old_shield_maximum = hp.shield_maximum;
    let row_shield = shield_at(&data, packed_level);
    let shield_maximum = shield_maximum_taken(hp, row_shield);
    hp.shield_maximum = shield_maximum;
    if hp.shield >= 1 && old_shield_maximum >= 1 {
        let shield_share = hp.shield.wrapping_mul(100_000) / old_shield_maximum;
        let shield_rescaled = shield_maximum.wrapping_mul(shield_share) / 100_000;
        hp.shield = (if delta >= 1 { hp.shield } else { 1 }).max(shield_rescaled);
    }
    e.refresh_hit_points();
}

pub fn change_data(w: &mut BattleWorld, me: EntityRef, row_name: &str, reset_target: bool) {
    match w.slot(me) {
        Slot::Character(_) => character_entity::change_data(w, me, row_name, reset_target),
        _ => change_data_base(w, me, row_name, reset_target),
    }
}

pub fn change_data_base(w: &mut BattleWorld, me: EntityRef, _row_name: &str, _reset_target: bool) {
    crate::refuse!("{} cannot take another data row", w.we(me).name())
}

/// (dispatch; CharacterEntity and TowerEntity override)
pub fn taunt(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    instigator: Option<EntityRef>,
    forced: Option<EntityRef>,
    phase: i32,
) -> ActionInstance {
    match w.slot(me) {
        Slot::Character(_) => character_entity::taunt(w, me, action, instigator, forced, phase),
        Slot::Tower(_) => tower_entity::taunt(w, me, action, instigator, forced, phase),
        _ => taunt_base(w, me, action, instigator, forced, phase),
    }
}

pub fn taunt_base(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    _instigator: Option<EntityRef>,
    _forced: Option<EntityRef>,
    _phase: i32,
) -> ActionInstance {
    crate::refuse!(
        "{} taunts the building {}, which is not modelled",
        name_of(w, action),
        w.we(me).name()
    )
}
