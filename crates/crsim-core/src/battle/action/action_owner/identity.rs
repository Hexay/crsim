//! ActionOwner:560-700: the owner's id, creator, kind, row, children, run-pass tick, context hit
//! points, rarity, object lookup, cloning, buffs and the area effect's parent.

use super::OwnerClass;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::{area_effect_entity as ae, character_entity as ch, world_entity as we};
use crate::pathfinding::combat::rarity_table::RarityTable;
use crate::pathfinding::grid_entities::EntityRef;

pub fn action_id(w: &BattleWorld, me: EntityRef) -> i32 {
    match OwnerClass::of(w, me) {
        c if c.world() => w.we(me).action_id(),
        OwnerClass::Projectile => w.proj(me).action_id(),
        _ => action_id_base(w, me),
    }
}

pub fn action_id_base(w: &BattleWorld, me: EntityRef) -> i32 {
    crate::refuse!("this owner has no id")
}

pub fn action_creator(w: &BattleWorld, me: EntityRef) -> Option<EntityRef> {
    match OwnerClass::of(w, me) {
        OwnerClass::Projectile => w.proj(me).action_creator(),
        _ => None,
    }
}

pub fn action_created(w: &BattleWorld, me: EntityRef) -> bool {
    match OwnerClass::of(w, me) {
        OwnerClass::Projectile => w.proj(me).action_created(),
        _ => false,
    }
}

pub fn action_area_effect(w: &BattleWorld, me: EntityRef) -> bool {
    match OwnerClass::of(w, me) {
        OwnerClass::AreaEffect => w.aoe(me).action_area_effect(),
        _ => false,
    }
}

pub fn action_row_name(w: &BattleWorld, me: EntityRef) -> String {
    match OwnerClass::of(w, me) {
        c if c.world() => w.we(me).action_row_name().to_owned(),
        OwnerClass::Projectile => w.proj(me).action_row_name(),
        _ => action_row_name_base(w, me),
    }
}

pub fn action_row_name_base(w: &BattleWorld, me: EntityRef) -> String {
    crate::refuse!("this owner has no data row")
}

pub fn action_attached_children(w: &mut BattleWorld, me: EntityRef) -> Vec<EntityRef> {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => ch::action_attached_children(w, me),
        _ => Vec::new(),
    }
}

pub fn action_run_pass_tick(w: &BattleWorld, me: EntityRef) -> i32 {
    match OwnerClass::of(w, me) {
        c if c.world() => we::action_run_pass_tick(w, me),
        _ => -1,
    }
}

pub fn context_hitpoints(w: &BattleWorld, me: EntityRef, level_index: i32) -> [i32; 2] {
    match OwnerClass::of(w, me) {
        c if c.world() => w.we(me).context_hitpoints(level_index),
        _ => crate::refuse!("the hit points of this owner, written into a context, are not modelled"),
    }
}

pub fn action_rarity(w: &BattleWorld, me: EntityRef) -> RarityTable {
    match OwnerClass::of(w, me) {
        c if c.world() => w.we(me).data.rarity,
        OwnerClass::Projectile => w.proj(me).action_rarity(),
        _ => crate::refuse!("this owner has no rarity"),
    }
}

pub fn live_object(w: &BattleWorld, me: EntityRef, id: i32) -> bool {
    match OwnerClass::of(w, me) {
        c if c.world() => we::live_object(w, me, id),
        _ => crate::refuse!("this owner cannot look up the battle's objects"),
    }
}

pub fn king_tower(w: &BattleWorld, me: EntityRef) -> bool {
    match OwnerClass::of(w, me) {
        c if c.world() => w.we(me).king_tower(),
        _ => false,
    }
}

pub fn may_be_cloned(w: &mut BattleWorld, me: EntityRef, instigator: Option<EntityRef>) -> bool {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => ch::may_be_cloned(w, me, instigator),
        _ => crate::refuse!("this owner cannot be cloned"),
    }
}

pub fn make_clone(
    w: &mut BattleWorld,
    me: EntityRef,
    instigator: Option<EntityRef>,
    action: crate::battle::action::action_ref::ActionRef,
) {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => ch::make_clone(w, me, instigator, action),
        _ => crate::refuse!("this owner cannot be cloned"),
    }
}

pub fn spawn_buff(w: &mut BattleWorld, me: EntityRef, action: &str, buff: &str, time_ms: i32, source: Option<EntityRef>) {
    match OwnerClass::of(w, me) {
        c if c.world() => we::spawn_buff(w, me, action, buff, time_ms, source),
        _ => crate::refuse!("this owner takes no buff from an action"),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_buff_parented(
    w: &mut BattleWorld,
    me: EntityRef,
    action: &str,
    buff: &str,
    time_ms: i32,
    source: Option<EntityRef>,
    source_as_parent: bool,
) {
    match OwnerClass::of(w, me) {
        c if c.world() => we::spawn_buff_parented(w, me, action, buff, time_ms, source, source_as_parent),
        _ => spawn_buff_parented_base(w, me, action, buff, time_ms, source, source_as_parent),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_buff_parented_base(
    w: &mut BattleWorld,
    me: EntityRef,
    action: &str,
    buff: &str,
    time_ms: i32,
    source: Option<EntityRef>,
    source_as_parent: bool,
) {
    if source_as_parent {
        crate::refuse!(
            "{action} puts a buff its source controls on an owner that is not a unit, not modelled"
        );
    }
    spawn_buff(w, me, action, buff, time_ms, source);
}

pub fn area_effect_parent(w: &BattleWorld, me: EntityRef) -> Option<EntityRef> {
    match OwnerClass::of(w, me) {
        OwnerClass::AreaEffect => ae::area_effect_parent(w, me),
        _ => None,
    }
}
