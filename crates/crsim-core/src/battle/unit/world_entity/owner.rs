//! The ActionOwner/SpawnHost answers (position, spawns, area effects, projectiles, filters,
//! census, ids). Split: level.rs holds the level and row changes and the taunt dispatch, taunt.rs
//! the taunt's calls. Field getters (`packedLevel`, `castId`,
//! `actionHitPoints`, `actionPackedLevel`, `actionRarity`) are the pub fields.

use std::sync::Arc;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::ActionHolder;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::functions::IntSupplier;
use crate::battle::data::client_17_456;
use crate::battle::filter::object_census::ObjectCensus;
use crate::battle::spawn::spawn_host;
use crate::battle::spawn::spawn_arguments::SpawnArguments;
use crate::battle::unit::area_effect_entity;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_entity;
use crate::battle::unit::character_spawns::{self, BuildingPlacement};
use crate::battle::unit::unit_data::UnitData;
use crate::pathfinding::grid_entities::EntityRef;

use super::{WorldEntity, action_holder, register_candidates};

impl WorldEntity {
    pub fn x(&self) -> i32 {
        self.view.x
    }

    pub fn action_x(&self) -> i32 {
        self.x()
    }

    pub fn y(&self) -> i32 {
        self.view.y
    }

    pub fn kind(&self) -> i32 {
        self.base.kind()
    }

    pub fn is_character(&self) -> bool {
        true
    }

    pub fn prestige(&self) -> i32 {
        0
    }

    pub fn leave(&mut self) {
        self.left = true;
    }

    pub fn action_character(&self) -> bool {
        true
    }

    pub fn action_id(&self) -> i32 {
        self.base.id()
    }

    pub fn action_row_name(&self) -> &str {
        &self.data.name
    }

    pub fn raise_lock_target(&mut self) {
        self.view.pending_flags |= self.view.flag_bits.lock_target();
    }
}

pub fn spawn_characters(w: &mut BattleWorld, me: EntityRef, arguments: &SpawnArguments) -> Vec<EntityRef> {
    character_spawns::spawn_characters(w, me, arguments)
}

pub fn hand_over_champion(w: &mut BattleWorld, me: EntityRef, child: EntityRef) {
    w.hand_over_champion(me, child);
}

pub fn building_placement<'a>(w: &'a BattleWorld, me: EntityRef, child: &Arc<UnitData>) -> BuildingPlacement<'a> {
    character_spawns::building_placement(w, me, child)
}

pub fn override_ability_button(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    let side = w.we(me).side();
    w.override_ability_button(side, action);
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_area_effect(
    w: &mut BattleWorld,
    me: EntityRef,
    action: &str,
    area_effect: &str,
    source: EntityRef,
    offset_x: i32,
    offset_y: i32,
    phase: i32,
    enemy: bool,
) {
    w.spawn_area_effect(me, action, area_effect, source, offset_x, offset_y, phase, enemy);
}

/// Gotcha: an absent spawn panics.
#[allow(clippy::too_many_arguments)]
pub fn spawn_area_effect_at(
    w: &mut BattleWorld,
    me: EntityRef,
    action: &str,
    area_effect: &str,
    source: EntityRef,
    x: Option<i32>,
    y: Option<i32>,
    offset_x: i32,
    offset_y: i32,
    on_spawned: Option<&str>,
    context: Option<ContextRef>,
    phase: i32,
    enemy: bool,
) {
    let x = x.unwrap_or_else(|| w.we(me).x());
    let y = y.unwrap_or_else(|| w.we(me).y());
    let spawned = w.spawn_area_effect_at(me, action, area_effect, source, x, y, offset_x, offset_y, phase, enemy);
    if let Some(on_spawned) = on_spawned {
        let spawned = spawned.expect("a spawned area effect");
        let cause = on_spawned_cause(w, source);
        area_effect_entity::run_on_spawned_caused(w, spawned, on_spawned, cause, context);
    }
}

/// The cause ActionToRunOnSpawned is scheduled with. 17.456: the source of any class (libg 0x11c1b74
/// passes it to 0x12afd10); 16.635 only a world entity's.
pub fn on_spawned_cause(w: &mut BattleWorld, source: EntityRef) -> Option<EntityRef> {
    if w.as_we(source).is_some() {
        return Some(action_holder(w, source));
    }
    client_17_456::plays(w.records().tables().version()).then(|| spawn_host::action_holder(w, source))
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_projectile(
    w: &mut BattleWorld,
    me: EntityRef,
    action: &str,
    projectile: &str,
    start_height: i32,
    aim_x: Option<&IntSupplier>,
    aim_y: Option<&IntSupplier>,
    spawn_class: bool,
    from_context: bool,
    target_id: Option<i32>,
    start_offset: i32,
    phase: i32,
    start: [Option<i32>; 2],
) {
    w.action_projectile_aimed(
        me,
        action,
        projectile,
        start_height,
        aim_x,
        aim_y,
        spawn_class,
        from_context,
        target_id,
        start_offset,
        phase,
        start,
    );
}

pub fn before_registration_visit(w: &mut BattleWorld, me: EntityRef) {
    let id = w.base_id(me);
    w.we_mut(me).view.id = id;
    let present = w.present_listed();
    register_candidates(w, me, &present);
}

/// None is `EntityActions.NONE`.
pub fn actions(w: &BattleWorld, me: EntityRef) -> Option<&ActionHolder> {
    w.we(me).action_holder.as_ref()
}

pub fn released_at_fold(w: &mut BattleWorld, me: EntityRef) {
    match w.slot(me) {
        Slot::Character(_) => character_entity::released_at_fold(w, me),
        _ => released_at_fold_base(w, me),
    }
}

pub fn released_at_fold_base(w: &mut BattleWorld, me: EntityRef) {
    w.we_mut(me).leave();
}

/// The subject is the entity: the filter module answers FilterSubject for its handle.
pub fn filter_subject(_w: &BattleWorld, me: EntityRef) -> EntityRef {
    me
}

pub fn action_filter_subject(w: &BattleWorld, me: EntityRef) -> EntityRef {
    filter_subject(w, me)
}

pub fn census(w: &BattleWorld, me: EntityRef) -> ObjectCensus<'_> {
    let entity = w.we(me);
    ObjectCensus::new(w.filter_subjects(), entity.side() & 1, entity.data.name.clone())
}

pub fn action_run_pass_tick(w: &BattleWorld, _me: EntityRef) -> i32 {
    w.holder.run_pass_tick()
}

pub fn live_object(w: &BattleWorld, _me: EntityRef, id: i32) -> bool {
    w.live_object(id).is_some()
}

