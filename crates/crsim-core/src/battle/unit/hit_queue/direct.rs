//! The damage entry's overloads, direct and queued hits (the reflect
//! is in reflect.rs).

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity;
use crate::pathfinding::combat::damage_result::DamageResult;
use crate::pathfinding::grid_entities::EntityRef;

use super::{entity_of, reference_drop, reflect, CarriedPushHitDue, DirectHitDue, HitQueue, QueuedHit};

impl HitQueue {
    pub fn deal_direct_hit(
        &mut self,
        attacker: Option<EntityRef>,
        target: EntityRef,
        damage: i32,
        direction_x: i32,
        direction_y: i32,
    ) {
        self.queued_hits.push(QueuedHit::Direct(DirectHitDue {
            attacker,
            target,
            damage,
            direction_x,
            direction_y,
            side: -1,
        }));
    }

    pub fn empty_queued_total(&mut self, entity: EntityRef) {
        let size = i32::try_from(self.queued_hits.len()).expect("queue below i32::MAX");
        self.queued_total_starts.insert(entity, size);
        self.doom_carry.remove(&entity);
    }

    /// The hit reached HitpointComp_applyHit 0x12fd494, which zeroes the doom total (hp comp +0x28) first.
    pub fn doom_zeroed(&mut self, entity: EntityRef) {
        self.doom_carry.remove(&entity);
    }

    pub fn deal_queued_damage(
        &mut self,
        target: EntityRef,
        damage: i32,
        direction_x: i32,
        direction_y: i32,
        side: i32,
    ) {
        self.queued_hits.push(QueuedHit::Direct(DirectHitDue {
            attacker: None,
            target,
            damage,
            direction_x,
            direction_y,
            side,
        }));
    }

    pub fn deal_carried_push_damage(
        &mut self,
        attacker: Option<EntityRef>,
        target: EntityRef,
        damage: i32,
        direction_x: i32,
        direction_y: i32,
        no_counter: bool,
    ) {
        self.queued_hits.push(QueuedHit::CarriedPush(CarriedPushHitDue {
            attacker,
            target,
            damage,
            direction_x,
            direction_y,
            no_counter,
        }));
    }
}

pub fn deal_damage_unattributed(
    w: &mut BattleWorld,
    target: EntityRef,
    damage: i32,
    direction_x: i32,
    direction_y: i32,
) -> DamageResult {
    deal_damage(w, None, target, damage, direction_x, direction_y)
}

pub fn deal_damage(
    w: &mut BattleWorld,
    attacker: Option<EntityRef>,
    target: EntityRef,
    damage: i32,
    direction_x: i32,
    direction_y: i32,
) -> DamageResult {
    deal_damage_passing(w, attacker, target, damage, direction_x, direction_y, false)
}

pub fn deal_damage_passing(
    w: &mut BattleWorld,
    attacker: Option<EntityRef>,
    target: EntityRef,
    damage: i32,
    direction_x: i32,
    direction_y: i32,
    passes_hidden: bool,
) -> DamageResult {
    deal_damage_for_side(w, attacker, target, damage, direction_x, direction_y, passes_hidden, -1)
}

#[allow(clippy::too_many_arguments)]
pub fn deal_damage_for_side(
    w: &mut BattleWorld,
    attacker: Option<EntityRef>,
    target: EntityRef,
    damage: i32,
    direction_x: i32,
    direction_y: i32,
    passes_hidden: bool,
    side: i32,
) -> DamageResult {
    deal_damage_full(w, attacker, target, damage, direction_x, direction_y, passes_hidden, side, false)
}

#[allow(clippy::too_many_arguments)]
pub fn deal_damage_full(
    w: &mut BattleWorld,
    attacker: Option<EntityRef>,
    target: EntityRef,
    damage: i32,
    direction_x: i32,
    direction_y: i32,
    passes_hidden: bool,
    side: i32,
    no_counter: bool,
) -> DamageResult {
    let Some(entity) = entity_of(w, target) else {
        return DamageResult::NOTHING;
    };
    let before = hit_points_of(w, entity);
    let result = world_entity::take_damage_full(
        w,
        entity,
        damage,
        0,
        direction_x,
        direction_y,
        passes_hidden,
        attacker,
        attacker,
        None,
        no_counter,
    );
    reflect(w, entity, attacker, before, result, direction_x, direction_y);
    let id = w.base_id(entity);
    w.events.damage_dealt(w.tick, id, damage, &result);
    if result.died {
        // A hit with no attacker kills for the side it was dealt for, if any.
        let killing_side = match attacker {
            Some(a) => w.we(a).side(),
            None => side,
        };
        world_entity::die_by_side(w, entity, attacker, killing_side);
    } else if result.landed {
        reference_drop(w, attacker, entity, false);
    }
    result
}

pub fn hit_points_of(w: &BattleWorld, entity: EntityRef) -> i32 {
    w.we(entity).hit_points.as_ref().map_or(0, |hp| hp.hit_points)
}
