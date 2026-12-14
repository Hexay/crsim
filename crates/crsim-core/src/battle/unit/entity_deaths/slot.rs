//! The death slot, its mana, the destroyed and death notices, the
//! destroyed listeners and the death's projectiles.

use std::sync::Arc;

use crate::battle::action::action_instance;
use crate::battle::action::action_run::Run;
use crate::battle::projectile::projectile_entity::ProjectileEntity;
use crate::battle::projectile::projectile_launcher;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::buff_component;
use crate::battle::unit::character_entity;
use crate::battle::unit::character_spawns;
use crate::battle::unit::king_elixir;
use crate::battle::unit::unit_data::UnitData;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

use super::{DestroyedListener, death_damage, king_elixir_add, pays, slot_death_action};

/// `CharacterSpawns.isClone(dying)` on a WorldEntity: only a character carries a clone answer.
fn clone_answer(w: &BattleWorld, dying: EntityRef) -> bool {
    w.as_ch(dying).is_some_and(|c| c.clone)
}

pub fn death_slot(w: &mut BattleWorld, dying: EntityRef, data: &Arc<UnitData>) {
    if !data.unmodelled_death_columns.is_empty() {
        crate::refuse!(
            "{} died, and what its row does as it dies is not modelled: [{}]",
            w.we(dying).name(),
            data.unmodelled_death_columns.join(", ")
        );
    }
    destroyed_notice(w, dying);
    if let Some(starting_buff) = data.starting_buff.as_deref() {
        for entity in w.holder.entities().to_vec() {
            if w.as_we(entity).is_some() {
                buff_component::remove_parented(w, entity, starting_buff, Some(dying));
            }
        }
    }
    death_mana(w, dying, data);
    if let Some(row) = data.death_area_effect.as_deref() {
        let (x, y, side, packed, name) = {
            let me = w.we(dying);
            (me.view.x, me.view.y, me.side(), me.packed_level, me.name().to_owned())
        };
        let (width, height) = (w.tile_map.width(), w.tile_map.height());
        let death_area = w.create_area_effect(
            row,
            character_spawns::inset(x, width),
            character_spawns::inset(y, height),
            side,
            packed,
            None,
            "death",
            &name,
        );
        if clone_answer(w, dying) {
            w.aoe_mut(death_area).mark_clone();
        }
    }
    character_spawns::buff_death_spawns(w, dying);
    world_entity::death_switches(w, dying);
    death_damage(w, dying, data);
    // Touchdown (libg 0x12a9ee4): no death spawn, character or projectile, while the field is frozen; a buff's still runs.
    if !w.touchdown_frozen() {
        character_spawns::death_spawn(w, dying, data);
        death_projectiles(w, dying, data);
    }
    death_notice(w, dying);
    if data.on_death_action.is_some() {
        slot_death_action(w, dying, data);
    }
}

pub fn death_mana(w: &mut BattleWorld, dying: EntityRef, data: &UnitData) {
    let side = w.we(dying).side();
    if data.mana_on_death < 1 || !pays(w, side) {
        return;
    }
    let amount = data.mana_on_death * king_elixir::SCALE;
    king_elixir_add(w, side, amount);
    let (tick, id) = (w.tick(), w.base_id(dying));
    w.events.death_mana_paid(tick, id, side, amount);
}

pub fn destroyed_notice(w: &mut BattleWorld, dying: EntityRef) {
    if w.deaths.destroyed_listeners.is_empty() {
        return;
    }
    let listeners = w.deaths.destroyed_listeners.clone();
    let (tick, dying_id) = (w.tick(), w.base_id(dying));
    w.events.destroyed_noticed(tick, dying_id, listeners.len() as i32);
    for listener in listeners {
        let destroyed = world_entity::filter_subject(w, dying);
        let (id, side) = (w.base_id(dying), w.we(dying).side());
        let cause = world_entity::action_holder(w, dying);
        let Some(run) = action_instance::take_run(w, listener.owner, listener.serial) else {
            continue;
        };
        let Run::RunActionOnTroopDestroyedRun(mut r) = run else {
            unreachable!("a destroyed listener is a RunActionOnTroopDestroyed run")
        };
        r.destroyed(w, listener.owner, listener.serial, destroyed, id, side, Some(cause));
        action_instance::put_run(w, listener.owner, listener.serial, Run::RunActionOnTroopDestroyedRun(r));
    }
}

pub fn listen_for_destroyed(
    w: &mut BattleWorld,
    owner: EntityRef,
    action: &str,
    listener: DestroyedListener,
) {
    w.deaths.destroyed_listeners.push(listener);
    let (tick, id) = (w.tick(), w.base_id(owner));
    w.events.destroyed_listening(tick, id, action, true);
}

/// Gotcha: removes the first equal listener only.
pub fn unlisten_for_destroyed(
    w: &mut BattleWorld,
    owner: EntityRef,
    action: &str,
    listener: DestroyedListener,
) {
    let listeners = &mut w.deaths.destroyed_listeners;
    if let Some(index) = listeners.iter().position(|&l| l == listener) {
        listeners.remove(index);
    }
    let (tick, id) = (w.tick(), w.base_id(owner));
    w.events.destroyed_listening(tick, id, action, false);
}

pub fn death_notice(w: &mut BattleWorld, dying: EntityRef) {
    if clone_answer(w, dying) {
        return;
    }
    for entity in w.holder.entities().to_vec() {
        if w.as_ch(entity).is_some() {
            character_entity::count_soul(w, entity, dying);
        }
    }
}

pub fn death_projectiles(w: &mut BattleWorld, dying: EntityRef, data: &UnitData) {
    let Some(row) = data.death_spawn_projectile.as_ref() else {
        return;
    };
    let clone = clone_answer(w, dying);
    let refused = if data.death_spawn_min_radius != 0 {
        Some("draws each one's radius")
    } else if data.spawn_limit > 0 {
        Some("counts them by what its spawner's limit has left")
    } else if clone && !row.deals_damage_or_spawns_characters() {
        Some("is a clone, whose projectiles carry it to what they spawn")
    } else {
        None
    };
    if let Some(refused) = refused {
        crate::refuse!(
            "{} launches {} as it dies and {}, not modelled",
            w.we(dying).name(),
            row.name,
            refused
        );
    }
    let count = data.death_spawn_count;
    let step = 360 / count;
    let radius = data.spawn_radius;
    let mut angle = data.spawn_angle_shift;
    let (x, y, side) = {
        let me = w.we(dying);
        (me.view.x, me.view.y, me.side())
    };
    let bottom = (side & 1) == 0;
    for _ in 0..count {
        let dx = fixed_math::div(fixed_math::sine1024(angle) * radius, 1024);
        let dy = fixed_math::div(fixed_math::sine1024(angle + 90) * radius, 1024);
        let made = ProjectileEntity::new(w, row, side);
        let projectile = w.push(Slot::Projectile(Box::new(made)));
        let (hx, hy) = if bottom { (x - dx, y + dy) } else { (x + dx, y - dy) };
        projectile_launcher::launch_on_death(w, projectile, dying, hx, hy);
        if clone {
            w.proj_mut(projectile).mark_clone();
        }
        w.launch(projectile);
        let (tick, dying_id, projectile_id) = (w.tick(), w.base_id(dying), w.base_id(projectile));
        w.events.death_projectile_launched(tick, dying_id, projectile_id);
        angle += step;
    }
}
