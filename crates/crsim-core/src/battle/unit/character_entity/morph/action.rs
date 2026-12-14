//! 17.456 Character_morph 0x12a6df8 as ActionMorph calls it: the new object takes the old one's place,
//! level, hit point share, buffs, clone mark and deploy state.

use std::sync::Arc;

use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_spawns;
use crate::battle::unit::unit_data::UnitData;
use crate::battle::unit::world_entity::take_hit_point_share;
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::grid::lane_assignment;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state as states;

use super::super::construct::construct_placed;
use super::super::{set_state, CharacterEntity};

/// `me` is the handle the made entity's slot will take (`EntityRef(w.slots.len())`).
pub fn action_morphed_from(w: &mut BattleWorld, me: EntityRef, old: EntityRef, data: Arc<UnitData>) -> CharacterEntity {
    let o = w.ch(old);
    let refused = if o.parent.is_some() {
        Some("a unit that rides on another")
    } else if o.entity.data.heal_on_morph || data.morph_time_ms >= 1 || data.building {
        // Character_morph 0x12a6df8 reads these three; an old building without HealOnMorph morphs as a unit does.
        Some("HealOnMorph, MorphTime or a building's kept target, which are not read")
    } else {
        None
    };
    if let Some(refused) = refused {
        crate::refuse!("{} morphing into {} asks for {}, not modelled", o.entity.name(), data.name, refused);
    }
    let name = format!("{}_{}", o.entity.name(), data.name);
    let from = &o.entity.view;
    let side = o.entity.side();
    // Battle_createCharacter 0x1003b44 insets the old place 250 from the arena edge (crafts MV1, RP5) and faces
    // the new object by side; Character_morph copies no facing (craft MV2) and passes lane -1, so 0x10033dc
    // picks the lane from the new place (native Q017242).
    let x = character_spawns::inset(from.x, w.tile_map.width());
    let y = character_spawns::inset(from.y, w.tile_map.height());
    let lane = lane_assignment::lane(w.tile_map, x, y, -1, 0);
    let (pending, pending_ms) = (from.pending_damage_amount, from.pending_damage_duration_ms);
    let level = packed_level::level(o.entity.packed_level);
    crate::trace!(w, "ActionMorph_execute", w.base_id(old), x, y);
    // libg Character_setLevel 0x12a46c8: adding the movement component sets MOVING.
    let state = if data.has_movement_component() { states::MOVING } else { states::STANDING };
    let made = construct_placed(w, data, name, side, x, y, level, lane, -1);
    assert_eq!(made, me, "the made entity's handle is the next slot");
    let view = &mut w.ch_mut(me).entity.view;
    view.state = state;
    view.deploy_countdown = 0;
    take_hit_point_share(w, me, old);
    // BuffComp vt+0x58/+0x60 (0x12f2718/0x12f2a44) carry every instance's state and the component's counters.
    w.ch_mut(me).entity.buffs = w.ch(old).entity.buffs.clone();
    let Some(Slot::Character(made)) = w.slots.pop() else {
        unreachable!("the made entity's slot")
    };
    let mut made = *made;
    // Character_morph hands the old pending pair to vt+0x1c0 (0x12ab304); a homing shot retargeted here hands it back.
    made.entity.add_pending_damage(pending, pending_ms);
    made
}

/// The old object's deploying or waiting state carries over; a SpawnAttach row waits with no countdown.
pub fn take_morph_state(w: &mut BattleWorld, me: EntityRef, old: EntityRef) {
    let state = w.ch(old).entity.view.state;
    if state == states::WAITING_TO_DEPLOY || state == states::DEPLOYING {
        set_state(w, me, state);
    } else if w.ch(old).entity.data.spawn_attach {
        w.ch_mut(me).entity.view.deploy_countdown = 0;
        set_state(w, me, states::WAITING_TO_DEPLOY);
    }
}
