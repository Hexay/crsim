//! Typed hits, an action's damage and an area effect's damage
//! queued for the drain (drain.rs).
//! Gotcha: a queued `DamageType` carries its actions as bare ids; the `_in` queues take the
//! adopted tree they belong to (see `TypedHit.tree`).

use crate::battle::action::action_owner;
use crate::battle::action::action_ref::TreeId;
use crate::battle::action::damage_type::DamageType;
use crate::battle::action::take_damage::Damage;
use crate::battle::unit::area_damage_type::AreaDamageType;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;

use super::{ActionDamageDue, HitQueue, QueuedHit, TypedHit};

impl HitQueue {
    /// With the tree `kind`'s actions are in.
    pub fn queue_typed_hit_from_area_in(
        &mut self,
        source: EntityRef,
        target: EntityRef,
        kind: DamageType,
        tree: Option<TreeId>,
        amount: i32,
        pulse_reduction: Option<i32>,
    ) {
        let mut hit = TypedHit::new(None, target, Some(kind), tree, amount, 0, 0, Some(source));
        hit.pulse_reduction = pulse_reduction;
        self.queued_hits.push(QueuedHit::Typed(hit));
    }
}

/// The target's DamageReduction as damage is queued for it (an area pulse, a buff tick, a damage-taking
/// action's hit), on 17.456 (else judged at the drain).
pub fn pulse_reduction(w: &BattleWorld, target: EntityRef) -> Option<i32> {
    w.hits.reduction_at_queue.then(|| crate::battle::unit::buff_component::reduction_percent(w, target))
}

/// With the tree `kind`'s actions are in.
pub fn queue_typed_hit_in(
    w: &mut BattleWorld,
    source: Option<EntityRef>,
    target: EntityRef,
    kind: DamageType,
    tree: Option<TreeId>,
    amount: i32,
) {
    let (tx, ty) = (w.we(target).view.x, w.we(target).view.y);
    let direction_x = source.map_or(0, |s| tx - w.we(s).view.x);
    let direction_y = source.map_or(0, |s| ty - w.we(s).view.y);
    let hit = TypedHit::new(source, target, Some(kind), tree, amount, direction_x, direction_y, None);
    w.hits.queued_hits.push(QueuedHit::Typed(hit));
}

pub fn queue_action_damage(
    w: &mut BattleWorld,
    cause: Option<EntityRef>,
    target: EntityRef,
    damage: &Damage,
    added: i32,
) {
    let source = cause.filter(|c| w.as_we(*c).is_some());
    let area_source = cause.filter(|c| w.as_aoe(*c).is_some());
    let projectile_source = cause.filter(|c| w.as_proj(*c).is_some());
    if let Some(cause) = cause
        && source.is_none()
        && area_source.is_none()
        && projectile_source.is_none()
        && damage.level_scaled
    {
        crate::refuse!(
            "a damage-taking action's hit scaled by the level of {}, neither a character nor an area effect, is not modelled",
            action_owner::action_row_name(w, cause)
        );
    }
    let (tx, ty) = (w.we(target).view.x, w.we(target).view.y);
    let mut direction_x = 0;
    let mut direction_y = 0;
    if let Some(s) = source {
        direction_x = tx - w.we(s).view.x;
        direction_y = ty - w.we(s).view.y;
    } else if let Some(a) = area_source {
        direction_x = tx - w.aoe(a).x;
        direction_y = ty - w.aoe(a).y;
    } else if let Some(p) = projectile_source {
        // Taken from the projectile's point as from a character's: the direction is kept only for a
        // death, and no recording holds one by such a hit.
        direction_x = tx - w.proj(p).x;
        direction_y = ty - w.proj(p).y;
    }
    if dropped_at_push(w, target, damage.damages_hidden) {
        return;
    }
    let queued_reduction = pulse_reduction(w, target);
    w.hits.queued_hits.push(QueuedHit::ActionDamage(ActionDamageDue {
        source,
        area_source,
        projectile_source,
        target,
        damage: damage.clone(),
        added,
        direction_x,
        direction_y,
        queued_reduction,
    }));
}

/// Whether HitQueue_push drops this hit (`immune_at_push`, 17.456); an area effect's hit comes there through
/// Damage_queue 0x13030b4 (craft NE1).
pub fn dropped_at_push(w: &mut BattleWorld, target: EntityRef, damages_hidden: bool) -> bool {
    let dropped = w.hits.damage_gated_at_push && immune_at_push(w, target, damages_hidden);
    if dropped {
        crate::trace!(w, "HitQueue_push", w.base_id(target), false);
    }
    dropped
}

/// libg HitQueue_push 0x1303770 queues a hit only for a target not immune then (0x12fe2dc -> 0x12fc52c:
/// NO_DAMAGE, dash or rider immunity, hidden unless DamagesHidden); the drain asks again (craft NE3).
fn immune_at_push(w: &BattleWorld, target: EntityRef, damages_hidden: bool) -> bool {
    super::takes_no_damage(w, target)
        || world_entity::untouchable(w, target)
        || !damages_hidden && world_entity::hidden(w, target)
}

pub fn queue_area_damage(
    w: &mut BattleWorld,
    source: EntityRef,
    target: EntityRef,
    damage: AreaDamageType,
) {
    if dropped_at_push(w, target, false) {
        return;
    }
    let direction_x = w.we(target).view.x - w.aoe(source).x;
    let direction_y = w.we(target).view.y - w.aoe(source).y;
    let mut hit = TypedHit::new(None, target, None, None, 0, direction_x, direction_y, Some(source));
    hit.area_damage = Some(damage);
    hit.pulse_reduction = pulse_reduction(w, target);
    w.hits.queued_hits.push(QueuedHit::Typed(hit));
}
