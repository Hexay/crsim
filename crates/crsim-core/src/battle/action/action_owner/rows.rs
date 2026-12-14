//! ActionOwner:234-345: the reroll and the two lifts, and the hosts of laser balls, guards,
//! counters, the Boss Bandit, marks and resolved objects, and the run on attached children.

use super::{OwnerClass, name_of};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::{character_entity as ch, world_entity as we};
use crate::pathfinding::grid_entities::EntityRef;

pub fn barb_barrel_re_roll(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) -> Option<ActionInstance> {
    match OwnerClass::of(w, me) {
        c if c.world() => Some(we::barb_barrel_re_roll(w, me, action, phase)),
        _ => barb_barrel_re_roll_base(w, me, action, phase),
    }
}

pub fn barb_barrel_re_roll_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) -> Option<ActionInstance> {
    crate::refuse!("{} rerolls an owner that is not a character, not modelled", name_of(w, action))
}

pub fn air_to_ground(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    phase: i32,
    instigator: Option<EntityRef>,
) -> Option<ActionInstance> {
    match OwnerClass::of(w, me) {
        c if c.world() => Some(we::air_to_ground(w, me, action, phase, instigator)),
        _ => air_to_ground_base(w, me, action, phase, instigator),
    }
}

pub fn air_to_ground_base(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    phase: i32,
    instigator: Option<EntityRef>,
) -> Option<ActionInstance> {
    crate::refuse!(
        "{} holds an owner that is neither a character nor a tower, not modelled",
        name_of(w, action)
    )
}

pub fn ground_to_air(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) -> Option<ActionInstance> {
    match OwnerClass::of(w, me) {
        c if c.world() => Some(we::ground_to_air(w, me, action, phase)),
        _ => ground_to_air_base(w, me, action, phase),
    }
}

pub fn ground_to_air_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) -> Option<ActionInstance> {
    crate::refuse!("{} lifts an owner that is not a character, not modelled", name_of(w, action))
}

pub fn laser_ball_host(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::AreaEffect => me,
        _ => laser_ball_host_base(w, me),
    }
}

pub fn laser_ball_host_base(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    crate::refuse!("a laser ball on an owner other than an area effect is not modelled")
}

pub fn guard_maker(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::AreaEffect => me,
        _ => guard_maker_base(w, me, action),
    }
}

pub fn guard_maker_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    crate::refuse!("{} on an owner other than an area effect, not modelled", name_of(w, action))
}

pub fn counter_host(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => me,
        _ => counter_host_base(w, me, action),
    }
}

pub fn counter_host_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    crate::refuse!("{} on an owner other than a character, not modelled", name_of(w, action))
}

pub fn boss_bandit_host(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => me,
        _ => boss_bandit_host_base(w, me, action),
    }
}

pub fn boss_bandit_host_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    crate::refuse!("{} on an owner other than a character, not modelled", name_of(w, action))
}

pub fn mark_host(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => me,
        _ => mark_host_base(w, me, action),
    }
}

pub fn mark_host_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    crate::refuse!("{} on an owner other than a character, not modelled", name_of(w, action))
}

pub fn resolved_objects_host(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::Character | OwnerClass::AreaEffect => me,
        _ => resolved_objects_host_base(w, me, action),
    }
}

pub fn resolved_objects_host_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    crate::refuse!("{} on an owner other than a character, not modelled", name_of(w, action))
}

pub fn run_on_attached(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    action_to_run: &str,
    instigator: Option<EntityRef>,
) {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => ch::run_on_attached(w, me, action, action_to_run, instigator),
        _ => run_on_attached_base(w, me, action, action_to_run, instigator),
    }
}

pub fn run_on_attached_base(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    action_to_run: &str,
    instigator: Option<EntityRef>,
) {
    crate::refuse!("{} on an owner other than a character, not modelled", name_of(w, action))
}
