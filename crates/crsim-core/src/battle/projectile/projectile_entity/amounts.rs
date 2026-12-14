//! A projectile's pending damage, damage amounts and the spawn-object view.

use super::{DEFLECTED_SPELL_TOWERS, DEFLECTED_TOWERS, DEFLECTED_UNITS, PERCENT, STEP_MS};
use super::ProjectileEntity;
use crate::battle::action::action_instance;
use crate::battle::action::action_run::Run;
use crate::battle::battle_entity::KIND_PROJECTILE;
use crate::battle::data::client_17_456;
use crate::battle::projectile::executioner_run;
use crate::battle::projectile::projectile_amounts;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::spawn::spawn_arguments::SpawnArguments;
use crate::battle::spawn::spawn_host;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_spawns;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::target::targeting_config::TargetingConfig;
use crate::pathfinding::target::targeting_state::TargetingState;

impl ProjectileEntity {
    pub fn take_first_visit(&mut self) -> bool {
        let first = self.first_visit;
        self.first_visit = false;
        first
    }

    pub fn scaling_globals(&self) -> ScalingGlobals {
        ScalingGlobals::standard()
    }

    pub fn undeflected_damage(&self) -> i32 {
        projectile_amounts::damage(&self.scaling_globals(), &self.data, self.packed_level)
    }

    pub fn undeflected_tower_damage(&self) -> i32 {
        projectile_amounts::tower_damage(&self.scaling_globals(), &self.data, self.packed_level)
    }

    pub fn action_x(&self) -> i32 {
        self.x
    }

    pub fn kind(&self) -> i32 {
        self.base.kind()
    }

    pub fn is_character(&self) -> bool {
        false
    }

    pub fn prestige(&self) -> i32 {
        0
    }
}

pub fn hit_heard(w: &mut BattleWorld, me: EntityRef, hit_id: i32, target: EntityRef) {
    let Some(holder) = w.proj(me).action_holder.as_ref() else {
        return;
    };
    let serials: Vec<u32> = holder.running.iter().map(|i| i.serial).collect();
    for &serial in serials.iter().rev() {
        let Some(mut run) = action_instance::take_run(w, me, serial) else {
            continue;
        };
        if let Run::ExecutionerRun(controller) = &mut run {
            executioner_run::hit(w, controller, hit_id, Some(target));
        }
        action_instance::put_run(w, me, serial, run);
    }
}

pub fn register_pending(w: &mut BattleWorld, me: EntityRef) {
    let p = w.proj(me);
    let Some(target) = p.target.filter(|_| p.data.homing) else {
        return;
    };
    let at = &w.we(target).view;
    let distance = fixed_math::guarded_distance(p.x - at.x, p.y - at.y);
    let flight_ms = fixed_math::div_or_zero(distance * STEP_MS, p.data.speed);
    let amount = pending_amount(w, me);
    w.we_mut(target).add_pending_damage(amount, flight_ms);
    w.proj_mut(me).pending_registered = true;
}

pub fn hand_back_pending(w: &mut BattleWorld, me: EntityRef) {
    let target = w.proj(me).target.expect("a hand-back with a target");
    let amount = pending_amount(w, me);
    w.we_mut(target).add_pending_damage(-amount, -1);
    w.proj_mut(me).pending_registered = false;
}

pub fn registered_pending_amount(w: &mut BattleWorld, me: EntityRef) -> i32 {
    let p = w.proj(me);
    if p.pending_registered && p.target.is_some() {
        pending_amount(w, me)
    } else {
        0
    }
}

pub fn release_pending(w: &mut BattleWorld, me: EntityRef) {
    let p = w.proj(me);
    if p.pending_registered && p.target.is_some() {
        hand_back_pending(w, me);
    }
}

pub fn pending_amount(w: &mut BattleWorld, me: EntityRef) -> i32 {
    let target = w.proj(me).target.expect("a pending amount with a target");
    if w.we(target).target_view.crown_tower_target {
        tower_damage(w, me)
    } else {
        damage(w, me)
    }
}

pub fn damage(w: &mut BattleWorld, me: EntityRef) -> i32 {
    let p = w.proj(me);
    let mut damage = p.undeflected_damage();
    if p.deflections >= 1 {
        damage = w.global_number(DEFLECTED_UNITS) * damage / PERCENT;
    }
    damage
}

pub fn tower_damage(w: &mut BattleWorld, me: EntityRef) -> i32 {
    let p = w.proj(me);
    let mut damage = p.undeflected_tower_damage();
    if p.deflections >= 1 {
        let spell = (p.data.deflect_behaviour & ProjectileData::USE_SPELLS_TOWER_DAMAGE_MUL) != 0;
        damage = w.global_number(if spell { DEFLECTED_SPELL_TOWERS } else { DEFLECTED_TOWERS })
            * damage
            / PERCENT;
    }
    damage
}

/// The projectile's ref stands for its asker view;
/// a GridEntities host answers `grid(me)` with `area_owner_view` (projectile_flight's AskerViews).
pub fn asker_view(_w: &BattleWorld, me: EntityRef) -> EntityRef {
    me
}

/// Its owner view is `area_owner_view`.
pub fn area_owner(_w: &BattleWorld, me: EntityRef) -> TargetingState {
    TargetingState::new(me, TargetingConfig::default())
}

/// Builds as its owner.
pub fn area_owner_view(w: &BattleWorld, me: EntityRef) -> GridEntity {
    let p = w.proj(me);
    GridEntity {
        flag_bits: w.flag_bits,
        name: p.name(),
        entity_type: KIND_PROJECTILE,
        side: p.side,
        ..GridEntity::default()
    }
}

/// A target's TargetView is its ref.
pub fn target_view(w: &BattleWorld, me: EntityRef) -> Option<EntityRef> {
    w.proj(me).target
}

/// Native 20261203-071751: Arrows2's first arrow spawns its Archer Queen as an area effect's spawn does.
/// Skeleton_chaos_2's landing: 261206 rows (Count 1, no on-spawned action) land
/// as crafts MDE, MDI and MDO show; 261209+ rows say it as Count 2 + ActionToRunOnSpawned, run per libg 0x11c1b74.
pub fn spawn_characters(w: &mut BattleWorld, me: EntityRef, arguments: &SpawnArguments) -> Vec<EntityRef> {
    if arguments.configuration.champion {
        return character_spawns::spawn_characters(w, me, arguments);
    }
    let p = w.proj(me);
    let legacy = arguments.count == 1 && arguments.action.is_none();
    if !(legacy || arguments.count == 2) || p.target.is_some() || p.data.damage != 0 {
        // 17.456: libg ActionSpawn_execute (0x11c1b74) spawns from any holder alike (rolling log's RageBarbarian).
        if client_17_456::plays(w.records().tables().version()) {
            return character_spawns::spawn_characters(w, me, arguments);
        }
        crate::refuse!(
            "{} spawns a character that is no champion by an action, other than a point landing of Count 1 \
             or 2 without damage, which is not modelled",
            p.data.name
        );
    }
    let (side, radius) = (p.side, arguments.configuration.collision_radius);
    let (x, y) = character_spawns::in_front(w, arguments.x, arguments.y, side, radius, radius);
    let at = SpawnArguments { x, y, count: 1, no_offset: true, ..arguments.clone() };
    let mut spawned = Vec::new();
    for _ in 0..if legacy { 2 } else { arguments.count } {
        for child in character_spawns::spawn_characters(w, me, &at) {
            if legacy {
                // Where the placement put the Skeleton, not the point (MDO: beside a Giant).
                let (cx, cy) = (spawn_host::x(w, child), spawn_host::y(w, child));
                w.spawn_area_effect_at(me, "", LANDING_AREA_EFFECT, me, cx, cy, 0, 0, 0, false);
            }
            spawned.push(child);
        }
    }
    spawned
}

const LANDING_AREA_EFFECT: &str = "SkeletonTrooper_Landing_AEO";
