//! ActionOwner:453-558: the target indicator, chain and net attack hosts, the Goblinstein and
//! champion abilities, the ability button, the group check and the Goblin Hut's life.

use super::{OwnerClass, name_of};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::group_chain::GroupChain;
use crate::battle::projectile::projectile_entity as pr;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::{area_effect_entity as ae, character_entity as ch};
use crate::battle::unit::{tower_entity as tw, world_entity as we};
use crate::pathfinding::grid_entities::EntityRef;

pub fn target_indicator_host(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => ch::target_indicator_host(w, me),
        _ => target_indicator_host_base(w, me),
    }
}

pub fn target_indicator_host_base(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    crate::refuse!("a target indicator attack on an owner other than a character is not modelled")
}

pub fn chain_attack_host(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => ch::chain_attack_host(w, me),
        _ => chain_attack_host_base(w, me),
    }
}

pub fn chain_attack_host_base(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    crate::refuse!("a chain projectile attack on an owner other than a character is not modelled")
}

pub fn net_attack_host(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => ch::net_attack_host(w, me),
        _ => net_attack_host_base(w, me),
    }
}

pub fn net_attack_host_base(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    crate::refuse!("a net attack on an owner other than a character is not modelled")
}

pub fn goblinstein_ability(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) -> Option<ActionInstance> {
    match OwnerClass::of(w, me) {
        OwnerClass::AreaEffect => Some(ae::goblinstein_ability(w, me, action, phase)),
        _ => goblinstein_ability_base(w, me, action, phase),
    }
}

pub fn goblinstein_ability_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) -> Option<ActionInstance> {
    crate::refuse!(
        "{} on an owner other than an area effect that follows, not modelled",
        name_of(w, action)
    )
}

pub fn champion_ability(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> Option<ActionInstance> {
    match OwnerClass::of(w, me) {
        OwnerClass::Tower => Some(tw::champion_ability(w, me, action)),
        _ => champion_ability_base(w, me, action),
    }
}

pub fn champion_ability_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> Option<ActionInstance> {
    crate::refuse!("{} on an owner other than a king, not modelled", name_of(w, action))
}

pub fn override_ability_button(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    match OwnerClass::of(w, me) {
        c if c.world() => we::override_ability_button(w, me, action),
        OwnerClass::Projectile => pr::override_ability_button(w, me, action),
        _ => override_ability_button_base(w, me, action),
    }
}

pub fn override_ability_button_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    crate::refuse!("{} on an owner other than a character, not modelled", name_of(w, action))
}

pub fn ready_champion_ability(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => ch::ready_champion_ability(w, me, action),
        _ => ready_champion_ability_base(w, me, action),
    }
}

pub fn ready_champion_ability_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    crate::refuse!("{} on an owner other than a character, not modelled", name_of(w, action))
}

pub fn use_ability(w: &mut BattleWorld, me: EntityRef, action: ActionRef, instigator: Option<EntityRef>) {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => ch::use_ability(w, me, instigator),
        _ => crate::refuse!("{} on an owner other than a character, not modelled", name_of(w, action)),
    }
}

pub fn perform_ability_button_override(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    match OwnerClass::of(w, me) {
        OwnerClass::Projectile => pr::perform_ability_button_override(w, me, action),
        _ => perform_ability_button_override_base(w, me, action),
    }
}

pub fn perform_ability_button_override_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    override_ability_button(w, me, action);
}

pub fn group_chain(w: &mut BattleWorld, me: EntityRef) -> GroupChain {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => ch::group_chain(w, me),
        _ => group_chain_base(w, me),
    }
}

pub fn group_chain_base(w: &mut BattleWorld, me: EntityRef) -> GroupChain {
    crate::refuse!("a group check on an owner other than a character is not modelled")
}

pub fn goblin_hut_life(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => me,
        _ => goblin_hut_life_base(w, me),
    }
}

pub fn goblin_hut_life_base(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    crate::refuse!("this owner cannot run a Goblin Hut's life state")
}
