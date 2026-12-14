//! The constructor and the lost-reference query, with the build and
//! hit-point helpers the other children share.

use std::sync::Arc;

use crate::battle::action::action_ref::ActionRef;
use crate::battle::data::failure::{Built, Failure};
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_component::SLOT as BUFF_SLOT;
use crate::battle::unit::unit_data::UnitData;
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::target::selection_chain::SelectionChain;
use crate::pathfinding::target::target_view::TargetView;
use crate::pathfinding::target::targeting_config::TargetingConfig;
use crate::pathfinding::target::targeting_state::TargetingState;

use super::{ALLOW_AOE_ATTACKS_WITHOUT_TARGET, WorldEntity};

/// `me` is the handle the entity's slot will take (`EntityRef(w.slots.len())`). The selection's
/// callbacks (attack timers held, stops-without-target, hit sink, time scaler, window walk,
/// deprioritized carrier) are the SelectionChainHost the visit builds; the rest is `new`'s.
pub fn construct(
    w: &mut BattleWorld,
    me: EntityRef,
    data: Arc<UnitData>,
    view: GridEntity,
    targeting_config: TargetingConfig,
    level: i32,
) -> WorldEntity {
    // Read here so a table without the global refuses at construction.
    aoe_attacks_without_target(w);
    let hitpoints = data.hitpoints;
    let mut entity = WorldEntity::new(w.flag_bits, data, view, level);
    entity.target_view = TargetView::new(me, Some(targeting_config.clone()));
    let load_first_hit = targeting_config.load_first_hit;
    let load_time = targeting_config.load_time;
    entity.targeting = TargetingState::new(me, targeting_config);
    entity.targeting.has_reference_listener = true;
    if load_first_hit {
        entity.targeting.load_timer_ms = load_time;
    }
    entity.selection = SelectionChain::new(w.tile_map.height());
    entity.targeting.alive_check_bypass = true;
    entity.selection.building_keeps_attacking = hitpoints != 0;
    entity.base.attach(BUFF_SLOT);
    entity.target_view.buff_component_present = true;
    entity.target_view.pending_damage_key = entity.packed_level;
    entity.target_view.hit_points_present = entity.hit_points.is_some();
    entity.target_view.crown_tower_target = entity.data.king || entity.data.summoner_tower;
    entity.refresh_hit_points();
    entity
}

pub fn stops_without_target(data: &UnitData, burst_progress_ms: i32, aoe_without_target: bool) -> bool {
    if !aoe_without_target {
        return true;
    }
    if data.self_as_aoe_center || burst_progress_ms > 0 {
        return false;
    }
    data.projectile.as_ref().is_none_or(|p| p.homing)
}

/// The global ALLOW_AOE_ATTACKS_WITHOUT_TARGET that `stops_without_target` takes.
pub fn aoe_attacks_without_target(w: &BattleWorld) -> bool {
    let records = w.records.as_ref().expect("a world with records");
    thrown(records.global_boolean(ALLOW_AOE_ATTACKS_WITHOUT_TARGET))
}

/// An error out of record or action building, thrown inside a step: a refusal stays one.
pub(crate) fn thrown<T>(r: Built<T>) -> T {
    match r {
        Ok(value) => value,
        Err(Failure::Unsupported(refusal)) => std::panic::panic_any(refusal),
        Err(other) => panic!("{other}"),
    }
}

/// The action row `name` built over the owner's binding, adopted into the world.
pub(crate) fn build_action(w: &mut BattleWorld, owner: EntityRef, name: &str) -> ActionRef {
    let rows = w.actions.clone().expect("a world with action rows");
    let built = thrown(rows.build(name, &w.binding(owner)));
    w.adopt(built)
}

/// Runs `f` on the entity's hit points taken out of its slot, so a queries host can hold `w`.
/// Gotcha: a query that reads the entity's own hit points sees none while `f` runs.
pub(crate) fn with_hit_points<R>(
    w: &mut BattleWorld,
    me: EntityRef,
    f: impl FnOnce(&mut BattleWorld, &mut HitPoints) -> R,
) -> Option<R> {
    let mut hp = w.we_mut(me).hit_points.take()?;
    let result = f(w, &mut hp);
    w.we_mut(me).hit_points = Some(hp);
    Some(result)
}
