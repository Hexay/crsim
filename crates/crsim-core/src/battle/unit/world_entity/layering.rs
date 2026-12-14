//! The height layers.
//! `flyingHeightOverride()`/`setFlyingHeightOverride` are the pub field; `world()` is `w`.

use crate::battle::action::action_holder::ActionHolder;
use crate::battle::data::client_17_456;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_entity::{self, MOVEMENT_SLOT};
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::r#move::movement_state::MovementState;

use super::WorldEntity;

impl WorldEntity {
    pub fn start_layering(&mut self) {
        self.layered = true;
    }

    pub fn has_movement_component(&self) -> bool {
        self.base.has_component(MOVEMENT_SLOT)
    }

    pub fn push_height(&mut self, delta: i32, floor: i32) {
        self.height_pushes.push([delta, floor]);
    }

    pub fn made_action_holder(&self) -> Option<&ActionHolder> {
        self.action_holder.as_ref()
    }
}

pub(super) fn fold_layer(w: &mut BattleWorld, me: EntityRef) {
    // libg GameObject_preTick 0x12bc304 folds every object's pushes; 16.635 only a mover's.
    if w.we(me).has_movement_component() || client_17_456::plays(w.records().tables().version()) {
        let e = w.we(me);
        let base = e.view.z;
        let mut total: i32 = 0;
        let mut low = base;
        let mut high = base;
        for push in &e.height_pushes {
            total += push[0];
            if push[1] > high {
                high = push[1];
            } else if push[1] < low {
                low = push[1];
            }
        }
        if let Some(movement) = height_samples_mut(w, me) {
            let count = movement.jump_heights.len().min(movement.jump_absolute_heights.len());
            for i in 0..count {
                total += movement.jump_heights[i];
                let floor = movement.jump_absolute_heights[i];
                if floor > high {
                    high = floor;
                } else if floor < low {
                    low = floor;
                }
            }
            movement.jump_heights.clear();
            movement.jump_absolute_heights.clear();
        }
        w.we_mut(me).view.height_offset = total.min(high - base).max(low - base);
    }
    w.we_mut(me).height_pushes.clear();
    if w.we(me).layered {
        let air = layer_air(w, me);
        w.we_mut(me).view.air = air;
    }
}

/// `heightSamples()` with the samples writable, as the fold clears them.
fn height_samples_mut(w: &mut BattleWorld, me: EntityRef) -> Option<&mut MovementState> {
    match w.slot(me) {
        Slot::Character(_) => character_entity::height_samples_mut(w, me),
        _ => None,
    }
}

pub fn height_samples(w: &BattleWorld, me: EntityRef) -> Option<&MovementState> {
    match w.slot(me) {
        Slot::Character(_) => character_entity::height_samples(w, me),
        _ => height_samples_base(w, me),
    }
}

pub fn height_samples_base(_w: &BattleWorld, _me: EntityRef) -> Option<&MovementState> {
    None
}

pub fn layer_air(w: &BattleWorld, me: EntityRef) -> bool {
    let e = w.we(me);
    let flags = e.view.flags;
    let air = (flags & w.flag_bits.force_is_air()) != 0;
    let ground = (flags & w.flag_bits.force_is_ground()) != 0;
    if air && ground {
        return e.view.z + e.view.height_offset > 0;
    }
    if air || ground {
        return air;
    }
    e.data.flying_height > 0
}

pub fn layer_ground(w: &BattleWorld, me: EntityRef) -> bool {
    let e = w.we(me);
    let flags = e.view.flags;
    let air = (flags & w.flag_bits.force_is_air()) != 0;
    let ground = (flags & w.flag_bits.force_is_ground()) != 0;
    if air && ground {
        return e.view.z + e.view.height_offset == 0;
    }
    if air || ground {
        return ground;
    }
    e.data.flying_height == 0
}

pub fn layer_hovering(w: &BattleWorld, me: EntityRef) -> bool {
    let forced = w.flag_bits.force_is_air() | w.flag_bits.force_is_ground();
    let e = w.we(me);
    (e.view.flags & forced) == 0 && e.data.hovering
}

pub fn raise_force_is_ground(w: &mut BattleWorld, me: EntityRef) {
    let bit = w.flag_bits.force_is_ground();
    w.we_mut(me).view.pending_flags |= bit;
}
