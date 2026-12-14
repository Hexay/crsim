//! The row swap, the attack sequence's projectile and entry answers and the blowdart runs.
//! Split: attack_actions.rs holds the hit and attack actions.

use std::sync::Arc;

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_run::Run;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::blowdart_controller_run::BlowdartControllerRun;
use crate::battle::unit::blowdart_damage_run::BlowdartDamageRun;
use crate::battle::unit::unit_data::UnitData;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::grid_entities::EntityRef;

use super::{WorldEntity, action_holder, build_action, damage_at, shield_at, shield_maximum_taken};

impl WorldEntity {
    pub fn attack_projectile(&self) -> Option<Arc<ProjectileData>> {
        let sequence = &self.data.attack_sequence;
        if sequence.replaces_attack() {
            sequence.entry_at(self.targeting.attack_sequence_index).projectile.clone()
        } else {
            self.data.projectile.clone()
        }
    }

    pub fn custom_first_projectile(&self) -> Option<Arc<ProjectileData>> {
        let sequence = &self.data.attack_sequence;
        if sequence.replaces_attack() {
            let index = self.targeting.attack_sequence_index;
            if index < 0 || index as usize >= sequence.entries.len() {
                crate::refuse!(
                    "{} reads its attack sequence entry {index} as listed, not modelled",
                    self.name()
                );
            }
            if let Some(first) = &sequence.entries[index as usize].custom_first_projectile {
                return Some(first.clone());
            }
        }
        self.data.custom_first_projectile.clone()
    }

    pub fn projectile_start_radius(&self) -> i32 {
        let sequence = &self.data.attack_sequence;
        if sequence.replaces_attack() {
            let radius = sequence
                .entry_at(self.targeting.attack_sequence_index)
                .custom_projectile_start_radius;
            if radius != -1 {
                return radius;
            }
        }
        self.data.projectile_start_radius
    }

    pub fn projectile_start_z(&self) -> i32 {
        let sequence = &self.data.attack_sequence;
        if sequence.replaces_attack() {
            let z = sequence
                .entry_at(self.targeting.attack_sequence_index)
                .custom_projectile_start_z;
            if z != -1 {
                return z;
            }
        }
        self.data.projectile_start_z
    }

    pub(crate) fn attack_action(&self) -> Option<String> {
        let sequence = &self.data.attack_sequence;
        if sequence.entries.is_empty() {
            None
        } else {
            sequence
                .entry_at(self.targeting.attack_sequence_index)
                .do_attack_action
                .clone()
        }
    }
}

pub fn swap_row(w: &mut BattleWorld, me: EntityRef, next: Arc<UnitData>) {
    let e = w.we_mut(me);
    let gains_or_loses = match &e.hit_points {
        None => next.hitpoints > 0,
        Some(_) => next.hitpoints <= 0,
    };
    if gains_or_loses {
        crate::refuse!("{} would gain or lose its hit points by taking {}", e.name(), next.name);
    }
    if e.hit_points.as_ref().is_some_and(|hp| hp.shield_maximum == 0)
        && shield_at(&next, e.packed_level) != 0
    {
        crate::refuse!(
            "{} would take {}, a row with a shield without a shield maximum, which is not modelled",
            e.name(),
            next.name
        );
    }
    e.data = next.clone();
    e.damage = damage_at(&ScalingGlobals::standard(), &e.data, e.packed_level);
    let row_shield = shield_at(&next, e.packed_level);
    let packed = e.packed_level;
    if let Some(hp) = e.hit_points.as_mut() {
        let maximum = level_scaling::hitpoints(
            &ScalingGlobals::standard(),
            next.hitpoints,
            packed,
            Some(&next.rarity),
            next.king,
            next.summoner_tower,
        );
        let shield_maximum = shield_maximum_taken(hp, row_shield);
        hp.maximum = maximum;
        hp.set_team_pool(0, maximum);
        hp.set_team_pool(1, maximum);
        hp.shield_maximum = shield_maximum;
    }
    e.refresh_hit_points();
}

/// Each select run is taken out of its instance for the call and put back by serial.
pub fn hand_projectile(
    w: &mut BattleWorld,
    me: EntityRef,
    projectile: Arc<ProjectileData>,
    target: Option<EntityRef>,
) -> Arc<ProjectileData> {
    let Some(holder) = w.we(me).action_holder.as_ref() else {
        return projectile;
    };
    let serials: Vec<u32> = holder.running.iter().map(|i| i.serial).collect();
    let mut projectile = projectile;
    for &serial in serials.iter().rev() {
        let instance = action_holder::holder_mut(w, me).instance_mut(serial).expect("a listed run");
        if !matches!(instance.run, Run::BlowdartDartSelectRun(_)) {
            continue;
        }
        let Run::BlowdartDartSelectRun(mut select) = std::mem::take(&mut instance.run) else {
            unreachable!()
        };
        projectile = select.select(w, projectile, target);
        if let Some(instance) = action_holder::holder_mut(w, me).instance_mut(serial) {
            instance.run = Run::BlowdartDartSelectRun(select);
        }
    }
    projectile
}

pub fn picks_projectile(w: &BattleWorld, me: EntityRef) -> bool {
    let Some(holder) = w.we(me).action_holder.as_ref() else {
        return false;
    };
    holder
        .running
        .iter()
        .any(|run| matches!(run.run, Run::BlowdartDartSelectRun(_)))
}

pub fn blowdart_controller(w: &mut BattleWorld, me: EntityRef, action: ActionRef, instigator: Option<EntityRef>) -> ActionInstance {
    let run = BlowdartControllerRun::new(w, action, me, instigator);
    ActionInstance::new(w, action, Run::BlowdartControllerRun(Box::new(run)))
}

pub fn blowdart_damage(w: &mut BattleWorld, me: EntityRef, action: ActionRef, instigator: Option<EntityRef>) -> ActionInstance {
    let run = BlowdartDamageRun::new(w, action, me, instigator);
    ActionInstance::new(w, action, Run::BlowdartDamageRun(Box::new(run)))
}

/// `entryActionRows.computeIfAbsent(name, build)`.
pub(super) fn entry_action_row(w: &mut BattleWorld, me: EntityRef, name: &str) -> ActionRef {
    if let Some(row) = w.we(me).entry_action_rows.get(name) {
        return *row;
    }
    let row = build_action(w, me, name);
    w.we_mut(me).entry_action_rows.insert(name.to_owned(), row);
    row
}

pub fn run_entry_action(w: &mut BattleWorld, me: EntityRef, target: Option<EntityRef>) {
    let name = w.we(me).attack_action().expect("an entry action");
    let row = entry_action_row(w, me, &name);
    let cause = target.map(|t| w.entity_of(t));
    let holder = action_holder(w, me);
    let instigator = cause.map(|c| action_holder(w, c));
    action_holder::schedule_caused(w, holder, row, OWN_DELAY, false, instigator);
}
