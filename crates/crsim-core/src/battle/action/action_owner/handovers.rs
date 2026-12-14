//! ActionOwner:355-442: hand-overs to a cause or a shooter, the warp, and the ghost, lumberjack,
//! burst and summon hosts.

use super::{OwnerClass, action_row_name, name_of};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::set_indicator_on_target::Candidate;
use crate::battle::projectile::projectile_entity as pr;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::{area_effect_entity as ae, character_entity as ch, world_entity as we};
use crate::pathfinding::grid_entities::EntityRef;

pub fn run_from_instigated(w: &mut BattleWorld, me: EntityRef, action: ActionRef, action_to_execute: &str, instigated: EntityRef) {
    match OwnerClass::of(w, me) {
        c if c.world() => we::run_from_instigated(w, me, action, action_to_execute, instigated),
        OwnerClass::AreaEffect => ae::run_from_instigated(w, me, action, action_to_execute, instigated),
        OwnerClass::Projectile => pr::run_from_instigated(w, me, action, action_to_execute, instigated),
        _ => run_from_instigated_base(w, me, action, action_to_execute, instigated),
    }
}

pub fn run_from_instigated_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef, action_to_execute: &str, instigated: EntityRef) {
    crate::refuse!(
        "{} hands {action_to_execute} to a cause that is not an arena entity, an area effect or a \
         projectile, not modelled",
        name_of(w, action)
    )
}

pub fn run_on_shooter(w: &mut BattleWorld, me: EntityRef, action: ActionRef, action_to_execute: &str) {
    match OwnerClass::of(w, me) {
        OwnerClass::Projectile => pr::run_on_shooter(w, me, action, action_to_execute),
        _ => run_on_shooter_base(w, me, action, action_to_execute),
    }
}

pub fn run_on_shooter_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef, action_to_execute: &str) {}

#[allow(clippy::too_many_arguments)]
pub fn launch_warp(
    w: &mut BattleWorld,
    me: EntityRef,
    hand_over: ActionRef,
    warp_row: Option<&str>,
    target: Option<&Candidate>,
    last_x: i32,
    last_y: i32,
) -> Option<ActionInstance> {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => Some(ch::launch_warp(w, me, hand_over, warp_row, target, last_x, last_y)),
        _ => launch_warp_base(w, me, hand_over, warp_row, target, last_x, last_y),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn launch_warp_base(
    w: &mut BattleWorld,
    me: EntityRef,
    hand_over: ActionRef,
    warp_row: Option<&str>,
    target: Option<&Candidate>,
    last_x: i32,
    last_y: i32,
) -> Option<ActionInstance> {
    crate::refuse!("{} on an owner other than a character, not modelled", name_of(w, hand_over))
}

pub fn warp(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => ch::warp(w, me, action, phase),
        _ => warp_base(w, me, action, phase),
    }
}

pub fn warp_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) {
    crate::refuse!("{} on an owner other than a character, not modelled", name_of(w, action))
}

pub fn ghost_evo_host(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => ch::ghost_evo_host(w, me, action),
        _ => ghost_evo_host_base(w, me, action),
    }
}

pub fn ghost_evo_host_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    crate::refuse!(
        "{} runs on {}, which is not a character, not modelled",
        name_of(w, action),
        action_row_name(w, me)
    )
}

pub fn lumberjack_ghost_host(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => me,
        _ => lumberjack_ghost_host_base(w, me, action),
    }
}

pub fn lumberjack_ghost_host_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    crate::refuse!(
        "{} runs on {}, which is not a character, not modelled",
        name_of(w, action),
        action_row_name(w, me)
    )
}

pub fn burst_attack_host(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        c if c.world() => we::burst_attack_host(w, me, action),
        _ => burst_attack_host_base(w, me, action),
    }
}

pub fn burst_attack_host_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    crate::refuse!(
        "{} runs on {}, which does not attack, not modelled",
        name_of(w, action),
        action_row_name(w, me)
    )
}

pub fn ghost_summon_host(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::AreaEffect => me,
        _ => ghost_summon_host_base(w, me),
    }
}

pub fn ghost_summon_host_base(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    crate::refuse!(
        "a summon run on {}, which is not an area effect, is not modelled",
        action_row_name(w, me)
    )
}
