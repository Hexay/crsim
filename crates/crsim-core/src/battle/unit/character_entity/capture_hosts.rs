//! The capture run's CaptureHost (`capture_*`; the private
//! `captureHost()` only returns it) and the WorldShapeSelectorHost (`shape_*`).

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner::name_of;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_run::Run;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::projectile::capture_run::CaptureRun;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::entity_filter_subject::EntityFilterSubject;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;

use crate::battle::unit::world_entity::build_action;

use super::TARGETING_SLOT;

/// `isActive(TARGETING_SLOT) && !deploying() && !waiting()`: the component is off while the
/// character deploys or waits to, as the combat gate has it. `deploying()`/`waiting()` are
/// private to group.rs/morph.rs, so their state reads are inlined.
pub(super) fn targeting_claims(w: &BattleWorld, me: EntityRef) -> bool {
    let entity = &w.ch(me).entity;
    entity.base.is_active(TARGETING_SLOT)
        && entity.view.state != grid_entity_state::DEPLOYING
        && entity.view.state != grid_entity_state::WAITING_TO_DEPLOY
}

pub fn capture_character(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) -> ActionInstance {
    let (tick, id, name) = (w.tick(), w.base_id(me), name_of(w, action));
    w.events.capture_started(tick, id, &name, phase);
    let run = CaptureRun::new(w, action, me);
    ActionInstance::new(w, action, Run::CaptureRun(Box::new(run)))
}

pub fn capture_owner(_w: &BattleWorld, me: EntityRef) -> EntityRef {
    me
}

pub fn capture_id(w: &BattleWorld, me: EntityRef) -> i32 {
    w.base_id(me)
}

pub fn capture_name(w: &BattleWorld, me: EntityRef) -> String {
    w.we(me).name().to_owned()
}

pub fn capture_x(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).view.x
}

pub fn capture_y(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).view.y
}

pub fn capture_world(w: &BattleWorld, _me: EntityRef) -> &BattleWorld {
    w
}

pub fn capture_action_holder(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    action_holder::holder_mut(w, me);
    me
}

pub fn capture_claims(w: &BattleWorld, me: EntityRef) -> bool {
    targeting_claims(w, me)
}

pub fn capture_query(w: &mut BattleWorld, me: EntityRef, radius: i32, filter: &GameObjectFilter) -> Vec<EntityRef> {
    w.object_query(me, radius, filter)
}

pub fn capture_passes(w: &BattleWorld, me: EntityRef, unit: EntityRef, filter: &GameObjectFilter) -> bool {
    let entity = w.we(me);
    filter
        .matches(&EntityFilterSubject::new(w, unit), entity.side() & 1, &entity.data.name)
        .unwrap_or_else(|r| std::panic::panic_any(r))
}

pub fn capture_buff(w: &mut BattleWorld, me: EntityRef, unit: EntityRef, buff: &str, time_ms: i32) {
    w.capture_buff(me, unit, buff, time_ms);
}

pub fn capture_schedule_on_owner(w: &mut BattleWorld, me: EntityRef, cause: EntityRef, action: &str) {
    action_holder::holder_mut(w, me);
    let built = build_action(w, me, action);
    action_holder::holder_mut(w, cause);
    action_holder::schedule_caused(w, me, built, OWN_DELAY, false, Some(cause));
}

pub fn capture_has_capture(w: &mut BattleWorld, me: EntityRef) {
    let view = &mut w.we_mut(me).view;
    view.pending_flags |= view.flag_bits.has_capture();
}

pub fn capture_hit_step(w: &BattleWorld, me: EntityRef, step_ms: i32) -> i32 {
    w.we(me).buffs.hit_speed(step_ms)
}

pub fn capture_hit(w: &mut BattleWorld, me: EntityRef, unit: EntityRef, damage_per_hit: i32) {
    let entity = w.we(me);
    let damage = level_scaling::scale(
        &ScalingGlobals::standard(),
        damage_per_hit,
        entity.packed_level,
        ScalingMode::CardDamage,
        Some(&entity.data.rarity),
    );
    w.hits.capture_hit(me, unit, damage);
}

pub fn shape_around(w: &mut BattleWorld, me: EntityRef, radius: i32, filter: &GameObjectFilter) -> Vec<EntityRef> {
    w.shape_query(me, radius, filter)
}

pub fn shape_owner_tags(w: &BattleWorld, me: EntityRef) -> i64 {
    w.we(me).view.flags
}

pub fn shape_owner_side(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).side()
}

pub fn shape_owner_x(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).view.x
}

pub fn shape_owner_y(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).view.y
}

pub fn shape_schedule_on_owner(
    w: &mut BattleWorld,
    me: EntityRef,
    action: &str,
    cause: Option<EntityRef>,
    context: Option<ContextRef>,
) {
    let built = build_action(w, me, action);
    action_holder::holder_mut(w, me);
    action_holder::schedule_with_context(w, me, built, OWN_DELAY, false, cause, context);
}
