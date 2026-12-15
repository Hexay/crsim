//! Everything the speed budget and the three movement gates ask about one entity, as one value.
//! Borrowed views: the gates build one per call, so nothing here copies or allocates.

use super::movement_state::MovementState;
use crate::pathfinding::entity_flags::EntityFlags;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeedInputs<'a> {
    pub flags: i64,
    pub flag_bits: &'static EntityFlags,
    pub state: i32,
    pub has_targeting_component: bool,
    pub dash_windup: i32,
    pub resume_delay_ms: i32,
    pub special_load_pending: i32,
    /// The entity's countdown, not `MovementState::block_countdown`.
    pub block_countdown_ms: i32,
    /// Empty means no modifiers.
    pub modifier_percents: &'a [i32],
    pub has_movement_component: bool,
    pub charge_progress: i32,
}

impl SpeedInputs<'static> {
    pub fn of(w: &impl GridEntities, entity: EntityRef, movement: Option<&MovementState>) -> Self {
        let e = w.grid(entity);
        SpeedInputs {
            flags: e.flags,
            flag_bits: e.flag_bits,
            state: e.state,
            has_targeting_component: false,
            dash_windup: 0,
            resume_delay_ms: 0,
            special_load_pending: 0,
            block_countdown_ms: e.block_countdown_ms,
            modifier_percents: &[],
            has_movement_component: movement.is_some(),
            charge_progress: movement.map_or(MovementState::CHARGE_INACTIVE, |m| m.charge_progress),
        }
    }
}
