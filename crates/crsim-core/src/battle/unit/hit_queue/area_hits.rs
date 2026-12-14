//! An area effect's typed hit and a filter form area effect's
//! damage, dealt at the drain.

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_component;
use crate::battle::unit::world_entity;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::pathfinding::grid_entities::EntityRef;

use super::{hit_points_of, reflect, takes_no_damage, type_action, TypedHit};

pub fn drain_area_typed_hit(w: &mut BattleWorld, hit: TypedHit) {
    let target = hit.target;
    let source = hit.area_source.expect("an area effect's typed hit");
    let kind = hit.kind.clone().expect("a typed hit's type");
    if kind.enable_level_scaling || kind.action_on_source.is_some() {
        crate::refuse!(
            "{} of a typed hit from {} scales by its source's level or runs an action on its source, not modelled",
            kind.name,
            w.aoe(source).data.name
        );
    }
    let no_damage = takes_no_damage(w, target);
    let amount = kind.pipeline_protected(hit.amount, no_damage, false, None, 0, |a| match hit.pulse_reduction {
        Some(percent) => buff_component::reduce_by(a, percent),
        None => buff_component::unprotected_reduction(w, target, a),
    });
    let damage_id = if kind.acquire_damage_id { w.next_hit_id() } else { 0 };
    let before = hit_points_of(w, target);
    let result = with_pulse_reduction(w, &hit, |w| {
        world_entity::take_typed_hit_caused(w, target, None, Some(source), amount, damage_id, 0, 0)
    });
    // The area effect is the hit's attacker: a reflecting target's reflect strikes nothing back.
    reflect(w, target, Some(source), before, result, 0, 0);
    if result.died {
        world_entity::die(w, target, Some(source));
    }
    if let Some(action) = kind.action_on_target {
        let holder = world_entity::action_holder(w, target);
        action_holder::schedule_caused(w, holder, type_action(hit.tree, &kind, action), OWN_DELAY, false, Some(source));
    }
    let target_id = w.base_id(target);
    w.events.typed_hit_dealt(w.tick, None, target_id, amount, damage_id, &result);
}

pub fn drain_area_damage(w: &mut BattleWorld, hit: TypedHit) {
    let target = hit.target;
    let source = hit.area_source.expect("an area effect's damage");
    if takes_no_damage(w, target) {
        return;
    }
    let (crown_tower, building) = (w.we(target).view.crown_tower, w.we(target).view.building);
    let base = hit.area_damage.as_ref().expect("an area damage type").amount(crown_tower, building);
    let area = w.aoe(source);
    let mut amount = level_scaling::scale(
        &ScalingGlobals::standard(),
        base,
        area.packed_level,
        ScalingMode::CardDamage,
        Some(&area.data.rarity),
    );
    amount = match hit.pulse_reduction {
        Some(percent) => buff_component::reduce_by(amount, percent),
        None => buff_component::unprotected_reduction(w, target, amount),
    }
    .max(0);
    if amount == 0 {
        return;
    }
    let before = hit_points_of(w, target);
    let result = with_pulse_reduction(w, &hit, |w| {
        world_entity::take_typed_hit_caused(w, target, None, Some(source), amount, 0, hit.direction_x, hit.direction_y)
    });
    // The area effect is the hit's attacker: a reflecting target's reflect strikes nothing back.
    reflect(w, target, Some(source), before, result, hit.direction_x, hit.direction_y);
    if result.died {
        world_entity::die(w, target, Some(source));
    }
    let target_id = w.base_id(target);
    w.events.typed_hit_dealt(w.tick, None, target_id, amount, 0, &result);
}

/// Deals with the entry DamageReduction skipped when the pulse already judged it.
fn with_pulse_reduction<R>(w: &mut BattleWorld, hit: &TypedHit, deal: impl FnOnce(&mut BattleWorld) -> R) -> R {
    with_entry_reduction(w, hit.pulse_reduction.map(|_| (hit.target, 0)), deal)
}

/// Deals with the target's entry DamageReduction fixed to the given percent (None: as it stands).
pub(super) fn with_entry_reduction<R>(
    w: &mut BattleWorld,
    fixed: Option<(EntityRef, i32)>,
    deal: impl FnOnce(&mut BattleWorld) -> R,
) -> R {
    let previous = std::mem::replace(&mut w.hits.entry_reduction_fixed, fixed);
    let result = deal(w);
    w.hits.entry_reduction_fixed = previous;
    result
}
