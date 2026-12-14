//! The answers the reference validator needs from outside the targeting pass; every default is
//! the standard 1v1 answer. An implementation that needs the world holds its own shared borrow.

use crate::pathfinding::grid_entities::EntityRef;

pub trait ValidatorQueries {
    fn avatar_count(&self) -> i32 {
        2
    }

    /// None means no excluded key.
    fn excluded_config_key(&self) -> Option<&str> {
        Some("HeistStorage3")
    }

    fn owner_ignores(&self, _target_id: i32) -> bool {
        false
    }

    fn maps_to_tower_slot(&self, _target: EntityRef) -> bool {
        false
    }

    fn non_character_owner_accepts(&self, _target: EntityRef) -> bool {
        false
    }

    fn attack_sequence_rejects(&self, _target: EntityRef) -> bool {
        false
    }

    fn carries_ignored_buff(&self, _target: EntityRef) -> bool {
        false
    }

    fn pending_damage_buff_holds(&self, _target: EntityRef) -> bool {
        false
    }

    fn pending_damage_is_recent(&self, _target: EntityRef, _duration: i32) -> bool {
        false
    }

    fn committed_damage(&self, _target: EntityRef, _key: i32) -> i32 {
        0
    }

    fn pending_damage_accepted(&self, _target: EntityRef, _amount: i32) -> bool {
        false
    }

    fn unkillable(&self, _target: EntityRef) -> bool {
        false
    }
}

/// `ValidatorQueries.standard1v1()`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StandardValidatorQueries;

impl ValidatorQueries for StandardValidatorQueries {}
