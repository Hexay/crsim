//! A projectile's registration and the actions it runs (capture host: capture_hosts.rs).

use std::sync::Arc;

use super::{action_holder, register_pending, release};
use crate::battle::action::action_holder::{self as holders, OWN_DELAY};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::Action;
use crate::battle::data::client_17_456;
use crate::battle::projectile::capture_run::CaptureRun;
use crate::battle::projectile::executioner_run::ExecutionerRun;
use crate::battle::projectile::projectile_binding::ProjectileBinding;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::projectile::rolling_run::RollingRun;
use crate::battle::spawn::spawn_host::UNMODELLED_CAST_ID;
use crate::battle::unit::area_effect_entity;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity::{self, build_action, thrown};
use crate::pathfinding::grid_entities::EntityRef;

/// The world's action `name` built with this projectile's binding, adopted into the world.
pub(crate) fn build_own(w: &mut BattleWorld, me: EntityRef, name: &str) -> ActionRef {
    let rows = w.actions.clone().expect("a world with action rows");
    let built = thrown(rows.build(name, &ProjectileBinding::new(w, me)));
    w.adopt(built)
}

fn action_name(w: &BattleWorld, action: ActionRef) -> String {
    w.tree(action.tree).get(action.id).name().to_owned()
}

/// `holder.schedule(action, OWN_DELAY, false, cause)`.
fn schedule_own(w: &mut BattleWorld, holder: EntityRef, action: ActionRef, cause: EntityRef) {
    holders::schedule_caused(w, holder, action, OWN_DELAY, false, Some(cause));
}

pub fn on_registered(w: &mut BattleWorld, me: EntityRef) {
    if let Some(row) = w.proj(me).data.on_starting_action.clone() {
        let starting = build_own(w, me, &row);
        let (tick, id, name) = (w.tick, w.base_id(me), action_name(w, starting));
        w.events.projectile_starting(tick, id, &name);
        let holder = action_holder(w, me);
        schedule_own(w, holder, starting, holder);
    }
    register_pending(w, me);
}

pub fn run_on_shooter(
    w: &mut BattleWorld,
    me: EntityRef,
    _action: ActionRef,
    action_to_execute: &str,
) {
    let Some(owner) = w.proj(me).owner else {
        // 17.456: an area effect's projectile runs it on the area effect (Lightning_crazy2_spawn_aeo, native OBL2).
        if let Some(area) = w.proj(me).area_launcher
            && client_17_456::plays(w.records().tables().version())
        {
            let built = area_effect_entity::build_action(w, area, action_to_execute);
            let cause = action_holder(w, me);
            schedule_own(w, area, built, cause);
        }
        return;
    };
    let built = build_action(w, owner, action_to_execute);
    let holder = world_entity::action_holder(w, owner);
    let cause = action_holder(w, me);
    schedule_own(w, holder, built, cause);
}

pub fn run_from_instigated(
    w: &mut BattleWorld,
    me: EntityRef,
    _action: ActionRef,
    action_to_execute: &str,
    instigated: EntityRef,
) {
    let built = build_own(w, me, action_to_execute);
    let holder = action_holder(w, me);
    schedule_own(w, holder, built, instigated);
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

pub fn mirrored_extra_spell(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    let tree = w.tree(action.tree);
    let Action::MirroredExtraSpell(spell) = tree.get(action.id) else {
        panic!("mirroredExtraSpell runs a MirroredExtraSpell");
    };
    w.cast_mirrored_extra_spell(me, &spell.projectile, &spell.row.name);
}

pub fn shoot_projectiles_across(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    w.shoot_projectiles_across(me, action);
}

pub fn change_projectile_data(w: &mut BattleWorld, me: EntityRef, row_name: &str) {
    let records = w.records.clone().expect("a world with records");
    let next = thrown(records.projectile(row_name));
    let data = w.proj(me).data.clone();
    // Structural equality: the serialized columns compare field by field.
    let same = serde_json::to_value(&*battle_columns(&next)).ok()
        == serde_json::to_value(&*battle_columns(&data)).ok();
    if !same {
        crate::refuse!(
            "{} swaps {} for {row_name}, whose columns differ",
            w.proj(me).name(),
            data.name
        );
    }
    let (tick, id) = (w.tick, w.base_id(me));
    w.events.projectile_swapped(tick, id, &data.name, row_name);
    w.proj_mut(me).data = next;
}

pub fn battle_columns(row: &Arc<ProjectileData>) -> Arc<ProjectileData> {
    Arc::new(ProjectileData {
        name: String::new(),
        on_starting_action: None,
        ..(**row).clone()
    })
}

pub fn projectile_deflected(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    cause: Option<EntityRef>,
) {
    let Some(deflector) = cause.filter(|&c| w.as_we(c).is_some()) else {
        crate::refuse!(
            "{} deflects {} without a unit as its cause, not modelled",
            action_name(w, action),
            w.proj(me).name()
        );
    };
    let side = w.we(deflector).side();
    let p = w.proj_mut(me);
    let before = p.deflections;
    p.deflections += 1;
    p.side = side;
    p.cast_id = UNMODELLED_CAST_ID;
    let (tick, id, name, by) = (w.tick, w.base_id(me), action_name(w, action), w.base_id(deflector));
    w.events.projectile_self_deflected(tick, id, &name, by);
    if before >= w.global_number("MAX_DEFLECTION_TIMES") {
        release(w, me);
    }
}

pub fn executioner_controller(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    phase: i32,
) -> ActionInstance {
    let (tick, id, name) = (w.tick, w.base_id(me), action_name(w, action));
    w.events.executioner_started(tick, id, &name, phase);
    let run = ExecutionerRun::new(w, action, me);
    ActionInstance::new(w, action, Run::ExecutionerRun(Box::new(run)))
}

pub fn rolling_projectile(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    phase: i32,
) -> ActionInstance {
    let run = RollingRun::new(w, action, me);
    let (tick, id, name) = (w.tick, w.base_id(me), action_name(w, action));
    w.events.roll_started(tick, id, &name, phase, run.destination_x, run.destination_y);
    ActionInstance::new(w, action, Run::RollingRun(Box::new(run)))
}

pub fn capture_character(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    phase: i32,
) -> ActionInstance {
    let (tick, id, name) = (w.tick, w.base_id(me), action_name(w, action));
    w.events.capture_started(tick, id, &name, phase);
    let run = CaptureRun::new(w, action, me);
    ActionInstance::new(w, action, Run::CaptureRun(Box::new(run)))
}

