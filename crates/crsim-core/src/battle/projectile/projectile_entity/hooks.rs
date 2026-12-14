//! A projectile's holder hooks, groups and the ActionOwner surface.

use super::ProjectileEntity;
use crate::battle::action::action_holder::{self as holders, ActionHolder};
use crate::battle::action::action_instance::{self, ActionInstance};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::defaults;
use crate::battle::action::damage_type::DamageType;
use crate::battle::data::client_17_456;
use crate::battle::projectile::executioner_run;
use crate::battle::projectile::projectile_flight;
use crate::battle::projectile::projectile_group::ProjectileGroupRef;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity;
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::combat::rarity_table::RarityTable;
use crate::pathfinding::grid_entities::EntityRef;

/// libg LogicProjectile_objectRemoved 0x12b8dd8: the target becomes the removed one's morph replacement
/// (ActionMorph), dropped for a homing projectile only under this global (false in 17.456; craft RP5).
const RESET_TARGET_FOR_MORPH: &str = "LOGIC_PROJECTILE_RESET_TARGET_FOR_MORPH_CHARACTERS";

impl ProjectileEntity {
    pub fn is_removable(&self) -> bool {
        self.released
    }

    pub fn is_grouped(&self) -> bool {
        self.group.is_some()
    }

    pub fn action_hit_points(&self) -> Option<&HitPoints> {
        None
    }

    pub fn action_packed_level(&self) -> i32 {
        self.packed_level
    }

    pub fn action_id(&self) -> i32 {
        self.base.id()
    }

    pub fn action_created(&self) -> bool {
        true
    }

    pub fn action_creator(&self) -> Option<EntityRef> {
        if self.owner.is_some() {
            self.owner
        } else {
            self.area_launcher
        }
    }

    pub fn action_rarity(&self) -> RarityTable {
        self.data.rarity
    }

    pub fn action_row_name(&self) -> String {
        self.data.name.clone()
    }

    pub fn set_variable(&mut self, key: i32, value: i32) {
        self.variables.insert(key, value);
    }
}

pub fn join_group(w: &mut BattleWorld, me: EntityRef, group: ProjectileGroupRef) {
    w.proj_mut(me).group = Some(group);
    w.projectile_groups[group.0 as usize].join(me);
}

pub fn post_hook(w: &mut BattleWorld, me: EntityRef) {
    projectile_flight::fly(w, me);
}

pub fn entity_removed(w: &mut BattleWorld, me: EntityRef, removed: EntityRef) {
    let removed_group = w.as_proj(removed).and_then(|m| m.group);
    let p = w.proj_mut(me);
    if p.area_launcher == Some(removed) {
        p.area_launcher = None;
    }
    if p.impact_parent == Some(removed) {
        p.impact_parent = None;
    }
    if p.area_target == Some(removed) {
        p.area_target = None;
    }
    if let Some(group) = p.group
        && removed_group == Some(group)
    {
        w.projectile_groups[group.0 as usize].leave(removed);
    }
    let Some(gone) = w.as_we(removed) else {
        return;
    };
    let libg = w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()));
    // GameObject_z 0x12ba3f4 counts a knocked unit's height: a shot at one killed in the air flies on up there.
    let gz = if libg { gone.view.z_total() } else { gone.view.z };
    let (gx, gy) = (gone.view.x, gone.view.y);
    let replacement = w.as_ch(removed).and_then(|c| c.morphed_into);
    let reset_for_morph = w.records.as_ref().is_some_and(|r| matches!(r.global_boolean(RESET_TARGET_FOR_MORPH), Ok(true)));
    let p = w.proj_mut(me);
    if p.target == Some(removed) {
        if p.data.homing {
            p.set_aim(gx, gy, gz);
        }
        p.target = replacement.filter(|_| !(p.data.homing && reset_for_morph));
    }
    if p.homing_target == Some(removed) {
        p.forget_homing_target();
    }
    if p.root == Some(removed) {
        p.root = None;
    }
    if p.owner == Some(removed) {
        p.owner = None;
    }
}

/// The holder is the projectile's ref, made on first use.
pub fn action_holder(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    holders::holder_mut(w, me);
    me
}

/// The serials of the projectile's running instances, walked by index.
fn running_serials(w: &BattleWorld, me: EntityRef) -> Option<Vec<u32>> {
    let holder = w.proj(me).action_holder.as_ref()?;
    Some(holder.running.iter().map(|i| i.serial).collect())
}

pub fn listened_damage(
    w: &mut BattleWorld,
    me: EntityRef,
    damage: i32,
    hit_id: i32,
    crown_tower: bool,
    target: Option<EntityRef>,
) -> i32 {
    let Some(serials) = running_serials(w, me) else {
        return damage;
    };
    let mut out = damage;
    for &serial in serials.iter().rev() {
        let Some(mut run) = action_instance::take_run(w, me, serial) else {
            continue;
        };
        match &mut run {
            Run::GiantBufferBuffRun(copy) => {
                let action = action_instance::action(w, me, serial);
                out = copy.damage(w, action, out, hit_id, crown_tower);
            }
            Run::ExecutionerRun(controller) => {
                out = executioner_run::damage(w, controller, out, hit_id, target);
            }
            _ => {}
        }
        action_instance::put_run(w, me, serial, run);
    }
    out
}

pub fn projectile_registered(w: &mut BattleWorld, me: EntityRef, spawned: EntityRef) {
    let Some(serials) = running_serials(w, me) else {
        return;
    };
    for &serial in serials.iter().rev() {
        let Some(run) = action_instance::take_run(w, me, serial) else {
            continue;
        };
        let action = action_instance::action(w, me, serial);
        let copy = match &run {
            Run::GiantBufferBuffRun(r) => r.projectile_copy(w, action, spawned),
            _ => None,
        };
        action_instance::put_run(w, me, serial, run);
        if let Some(copy) = copy {
            let instance = ActionInstance::new(w, action, Run::GiantBufferBuffRun(Box::new(copy)));
            let tags = defaults::tags(&w.tree(action.tree), action.id);
            holders::holder_mut(w, spawned).list(instance, tags);
        }
    }
}

pub fn has_action_holder(w: &BattleWorld, me: EntityRef) -> bool {
    w.proj(me).action_holder.is_some()
}

pub fn carries_runs(w: &BattleWorld, me: EntityRef) -> bool {
    w.proj(me).action_holder.as_ref().is_some_and(|h| !h.running.is_empty())
}

pub fn actions(w: &BattleWorld, me: EntityRef) -> Option<&ActionHolder> {
    w.proj(me).action_holder.as_ref()
}

pub fn variable(w: &BattleWorld, me: EntityRef, key: i32) -> i32 {
    w.proj(me).variables.get(&key).copied().unwrap_or_else(|| w.variable_start(key))
}

pub fn override_ability_button(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    let side = w.proj(me).side;
    w.override_ability_button(side, action);
}

pub fn perform_ability_button_override(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    if let Some(owner) = w.proj(me).owner {
        world_entity::override_ability_button(w, owner, action);
    }
}

pub fn kill_by(_w: &mut BattleWorld, _me: EntityRef, _killer: Option<EntityRef>) {
    crate::refuse!("killing a projectile is not modelled");
}

pub fn queue_typed_hit(
    _w: &mut BattleWorld,
    _me: EntityRef,
    _source: Option<EntityRef>,
    _amount: i32,
    _kind: &DamageType,
) {
    crate::refuse!("a typed hit on a projectile is not modelled");
}
