//! The battle's answers to the target validator: lethal pending damage, the dash and healing
//! tests and the committed damage at the target's level. A target view is its entity's handle,
//! so the entity of a target is the target itself.

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_component;
use crate::battle::unit::character_entity::TARGETING_SLOT;
use crate::battle::unit::combat_gate::WorldViews;
use crate::battle::unit::world_entity;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::target::validator_queries::ValidatorQueries;

/// `world` is the shared borrow the trait's methods read.
#[derive(Clone, Copy)]
pub struct BattleValidatorQueries<'a> {
    pub w: &'a BattleWorld,
}

impl ValidatorQueries for BattleValidatorQueries<'_> {
    fn pending_damage_accepted(&self, target: EntityRef, amount: i32) -> bool {
        lethal(self.w, target, amount)
    }

    fn pending_damage_is_recent(&self, target: EntityRef, duration: i32) -> bool {
        let entity = self.w.we(target);
        if !entity.base.is_active(TARGETING_SLOT) {
            return false;
        }
        let windup = entity.targeting.dash_windup_ms;
        windup > 0 && entity.data.dash_immune_to_damage_time_ms >= 1 && windup <= duration
    }

    fn attack_sequence_rejects(&self, target: EntityRef) -> bool {
        untouchable(self.w, target, true)
    }

    fn unkillable(&self, target: EntityRef) -> bool {
        world_entity::unkillable(self.w, target)
    }

    fn pending_damage_buff_holds(&self, target: EntityRef) -> bool {
        let entity = self.w.we(target);
        // 17.456 moved heal buffs to the per-hit Heal column; recorded battles still count them.
        entity.buffs.items.iter().any(|i| {
            i.buff.heal_per_second >= 1 || i.buff.per_hit.as_ref().is_some_and(|p| p.heal >= 1)
        })
    }

    fn committed_damage(&self, target: EntityRef, key: i32) -> i32 {
        let data = &self.w.we(target).data;
        level_scaling::hitpoints(
            &ScalingGlobals::standard(),
            data.hitpoints,
            key,
            Some(&data.rarity),
            data.king,
            data.summoner_tower,
        )
    }
}

pub fn lethal(w: &BattleWorld, entity: EntityRef, amount: i32) -> bool {
    let hit_points = w.we(entity).hit_points.as_ref().expect("lethal asked of an entity with hit points");
    if hit_points.shield > 0 {
        return false;
    }
    if untouchable(w, entity, true) {
        return false;
    }
    buff_component::damage_reduction(w, entity, amount).max(1) >= hit_points.hit_points
}

fn untouchable(w: &BattleWorld, entity: EntityRef, dash_immunity: bool) -> bool {
    world_entity::untouchable_dash(w, entity, dash_immunity)
}

/// The world views answer the validator as the battle does (the selection host hands them out).
impl ValidatorQueries for WorldViews<'_, '_> {
    fn attack_sequence_rejects(&self, target: EntityRef) -> bool {
        BattleValidatorQueries { w: self.w }.attack_sequence_rejects(target)
    }

    fn pending_damage_buff_holds(&self, target: EntityRef) -> bool {
        BattleValidatorQueries { w: self.w }.pending_damage_buff_holds(target)
    }

    fn pending_damage_is_recent(&self, target: EntityRef, duration: i32) -> bool {
        BattleValidatorQueries { w: self.w }.pending_damage_is_recent(target, duration)
    }

    fn committed_damage(&self, target: EntityRef, key: i32) -> i32 {
        BattleValidatorQueries { w: self.w }.committed_damage(target, key)
    }

    fn pending_damage_accepted(&self, target: EntityRef, amount: i32) -> bool {
        BattleValidatorQueries { w: self.w }.pending_damage_accepted(target, amount)
    }

    fn unkillable(&self, target: EntityRef) -> bool {
        BattleValidatorQueries { w: self.w }.unkillable(target)
    }
}
