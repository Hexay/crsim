//! Morphs, live and buff spawns.

use super::riders::ring_turn;
use super::{clone_spawn, inset, next_spawn, spawned_row, standing};
use crate::battle::action::action_holder;
use crate::battle::data::client_17_456;
use crate::battle::entity_holder;
use crate::battle::spawn::spawn_placement;
use crate::battle::unit::attack_sequence::AttackSequence;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::buff_instance::BuffInstance;
use crate::battle::unit::character_entity;
use crate::battle::unit::world_entity::thrown;
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::EntityRef;

pub fn morph(w: &mut BattleWorld, old: EntityRef) {
    let row = w.ch(old).entity.data.spawn_pathfind_morph.clone().expect("a morph row");
    let data = spawned_row(w, &row);
    refuse_continuous_referencing(w, old);
    refuse_listed_morph(w, old);
    let handle = EntityRef(u32::try_from(w.slots.len()).expect("arena below u32::MAX"));
    let entity = character_entity::morphed_from(w, handle, old, data);
    let made = w.push(Slot::Character(Box::new(entity)));
    assert_eq!(made, handle, "the morph made no other slot");
    relist_morph(w, old, made);
    w.ch_mut(made).set_start_on_admission();
    entity_holder::add_registered(w, made);
    character_entity::start_deploying_after_morph(w, made);
    w.ch_mut(old).morphed_away();
    let tick = w.tick;
    let (old_id, made_id) = (w.base_id(old), w.base_id(made));
    w.events.morphed(tick, old_id, made_id);
}

/// 17.456 ActionMorph: the new object is admitted (its starting action then runs) and takes the old one's
/// place in the targeting references the old one's removal drops. Added without the registration visit: libg
/// ActionMorph_execute 0x11ad0f0 is Character_morph's one caller with deferredAdd 0, whose add takes the holder's
/// start-components flag, unset in play (crafts MK1-MK3: the dummy stands at the old unit's place).
pub fn action_morph(w: &mut BattleWorld, old: EntityRef, row: &str) {
    let data = spawned_row(w, row);
    refuse_continuous_referencing(w, old);
    refuse_listed_morph(w, old);
    let handle = EntityRef(u32::try_from(w.slots.len()).expect("arena below u32::MAX"));
    let entity = character_entity::action_morphed_from(w, handle, old, data);
    let made = w.push(Slot::Character(Box::new(entity)));
    assert_eq!(made, handle, "the morph made no other slot");
    relist_morph(w, old, made);
    if w.ch(old).clone {
        character_entity::mark_clone(w, made, Some(old));
    }
    w.ch_mut(made).set_start_on_admission();
    entity_holder::add(w, made);
    character_entity::take_morph_state(w, made, old);
    let o = w.ch_mut(old);
    o.morphed_away();
    // A second morph's removal finds the references already on the first new object (native Q016132).
    o.morphed_into.get_or_insert(made);
    let tick = w.tick;
    let (old_id, made_id) = (w.base_id(old), w.base_id(made));
    w.events.morphed(tick, old_id, made_id);
}

fn refuse_continuous_referencing(w: &BattleWorld, old: EntityRef) {
    // 17.456 Targeting_onTargetRemoved 0x12f988c takes the replacement and, under AttackSequenceMode (data +0x3e8),
    // clears the attack before the load: removal_notice::entity_removed (native Q007560).
    if relists_morph(w) {
        return;
    }
    for &entity in &w.present {
        let e = w.we(entity);
        if e.data.attack_sequence.mode != AttackSequence::MODE_NONE && e.targeting.reference == Some(old) {
            crate::refuse!(
                "{} is a continuous-damage attacker referencing {} as it morphs, whose replacement is not modelled",
                e.name(),
                w.we(old).name()
            );
        }
    }
}

fn relists_morph(w: &BattleWorld) -> bool {
    w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()))
}

/// 17.456: Character_morph 0x12a6df8 appends the new id to every `+0x60` list holding the old one
/// (GameObject_listHolds 0x12ba934, listAppend 0x12ba8d0); a projectile then drops the old id as it leaves
/// (LogicProjectile_objectRemoved 0x12b8dd8), an area effect keeps it.
fn relist_morph(w: &mut BattleWorld, old: EntityRef, made: EntityRef) {
    if !relists_morph(w) {
        return;
    }
    let (held, new) = (w.base_id(old), w.base_id(made));
    let entities: Vec<EntityRef> = w.holder.entities().to_vec();
    for entity in entities {
        match w.slot_mut(entity) {
            Slot::Projectile(projectile) if projectile.hit_ids.contains(&held) => {
                projectile.hit_ids.retain(|&id| id != held);
                projectile.hit_ids.push(new);
            }
            Slot::AreaEffect(area_effect) => {
                if area_effect.struck.contains(&held) {
                    area_effect.struck.push(new);
                }
                if area_effect.reached.contains(&held) {
                    area_effect.reached.push(new);
                }
            }
            _ => {}
        }
    }
}

pub fn refuse_listed_morph(w: &mut BattleWorld, old: EntityRef) {
    if relists_morph(w) {
        return;
    }
    let held = w.base_id(old);
    for &entity in w.holder.entities() {
        let list = match w.slot(entity) {
            Slot::Projectile(projectile) if projectile.hit_ids.contains(&held) => {
                Some(format!("the hit list of {}", projectile.name()))
            }
            Slot::AreaEffect(area_effect)
                if area_effect.struck_list_holds(held) || area_effect.reached_list_holds(held) =>
            {
                Some(format!(
                    "the hit-once list of {}",
                    crate::battle::spawn::spawn_host::name(w, entity)
                ))
            }
            _ => None,
        };
        if let Some(list) = list {
            crate::refuse!(
                "{} morphs while {} holds it, which the game would list the new object in too, not modelled",
                w.we(old).name(),
                list
            );
        }
    }
}

pub fn live_spawn(w: &mut BattleWorld, spawner: EntityRef, row: &str, count: i32, radius: i32) {
    let data = w.ch(spawner).entity.data.clone();
    let child = spawned_row(w, row);
    if radius != 0 && data.death_spawn_min_radius != 0 {
        crate::refuse!(
            "{}'s spawner draws the ring its children stand on, which is not modelled",
            w.we(spawner).name()
        );
    }
    if child.hitpoints <= 0
        || child.building
        || child.spawn_pathfind_speed != 0
        || child.on_starting_action.is_some()
    {
        crate::refuse!(
            "{}'s spawner makes {}, without hit points, a building, pathing to its point or starting an action, which is not modelled",
            w.we(spawner).name(),
            child.name
        );
    }
    let from_x = w.we(spawner).view.x;
    let from_y = w.we(spawner).view.y;
    for i in 0..count {
        let at = spawn_placement::position_turn(
            from_x,
            from_y,
            i,
            count,
            false,
            radius,
            ring_turn(w, spawner),
            data.collision_radius + child.collision_radius,
            w.we(spawner).side() & 1,
            w.tile_map.width() * CELL_UNITS,
            &standing(w, child.collision_radius),
        );
        let x = inset(at[0], w.tile_map.width());
        let y = inset(at[1], w.tile_map.height());
        let name = w.we(spawner).name().to_owned();
        let made = next_spawn(w, &name);
        let side = w.we(spawner).side();
        let level = packed_level::level(packed_level::pack(w.we(spawner).packed_level, &child.rarity));
        let spawned =
            character_entity::spawned(w, child.clone(), format!("{name}_{made}"), side, x, y, level);
        if data.spawn_character_with_deploy {
            character_entity::start_deploying(w, spawned);
        }
        clone_spawn(w, spawner, spawned);
        entity_holder::add_registered(w, spawned);
        let tick = w.tick;
        let (source_id, child_id) = (w.base_id(spawner), w.base_id(spawned));
        w.events.character_spawned(tick, source_id, child_id, x, y);
        if action_holder::holder(w, spawner).is_some() {
            action_holder::child_spawned(w, spawner, child_id);
        }
    }
}

pub fn buff_spawn(w: &mut BattleWorld, carrier: EntityRef, instance: &BuffInstance) {
    let buff = instance.buff.clone();
    if w.as_ch(carrier).is_none_or(|spawner| spawner.entity.data.building) {
        crate::refuse!(
            "{} carries {}, whose spawner fires on a tower or a building, which is not modelled",
            w.we(carrier).name(),
            buff.name
        );
    }
    let spawner = carrier;
    let data = w.ch(spawner).entity.data.clone();
    let child = thrown(w.records().unit(buff.spawn_object.as_deref().expect("a spawn object")));
    if child.hitpoints <= 0
        || child.building
        || child.spawn_pathfind_speed != 0
        || child.on_starting_action.is_some()
    {
        crate::refuse!(
            "{}'s spawner makes {}, without hit points, a building, pathing to its point or starting an action, which is not modelled",
            buff.name,
            child.name
        );
    }
    let grouped =
        child.group_max_size >= 1 && w.ch(spawner).chained && data.name == child.name;
    if grouped && character_entity::chain_size(w, spawner) >= child.group_max_size {
        return;
    }
    let at = spawn_placement::position_reach(
        w.we(spawner).view.x,
        w.we(spawner).view.y,
        0,
        1,
        false,
        0,
        data.collision_radius + child.collision_radius,
        w.we(spawner).side() & 1,
        w.tile_map.width() * CELL_UNITS,
        &standing(w, child.collision_radius),
    );
    let x = inset(at[0], w.tile_map.width());
    let y = inset(at[1], w.tile_map.height());
    let name = w.we(spawner).name().to_owned();
    let made = next_spawn(w, &name);
    let side = w.we(spawner).side();
    let level = packed_level::level(packed_level::pack(w.we(spawner).packed_level, &child.rarity));
    let spawned =
        character_entity::spawned(w, child.clone(), format!("{name}_{made}"), side, x, y, level);
    if grouped {
        character_entity::link_spawn_into_chain(w, spawner, spawned);
    }
    clone_spawn(w, spawner, spawned);
    let required = if buff.spawner_alive_required { w.base_id(spawner) } else { 0 };
    entity_holder::add_registered_required(w, spawned, required);
    let tick = w.tick;
    let (source_id, child_id) = (w.base_id(spawner), w.base_id(spawned));
    w.events.character_spawned(tick, source_id, child_id, x, y);
}
