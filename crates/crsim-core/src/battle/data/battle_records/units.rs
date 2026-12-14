//! The facade's unit methods (see UnitRecords).

use std::sync::Arc;

use super::BattleRecords;
use crate::battle::data::client_17_456;
use crate::battle::data::failure::Built;
use crate::battle::data::unit_records::UnitRecords;
use crate::battle::unit::unit_data::UnitData;

impl BattleRecords {
    /// A unit or a building as the battle reads it (see UnitRecords::unit).
    pub fn unit(&self, name: &str) -> Built<Arc<UnitData>> {
        if self.client_17_456 {
            client_17_456::check_unit(self.tables(), name)?;
        }
        self.unit_records.unit(self, name)
    }

    /// The global id of a unit's row: the characters table's, else the buildings table's; None
    /// for neither.
    pub fn unit_global_id(&self, name: &str) -> Built<Option<i32>> {
        self.unit_records.unit_global_id(&self.tables, name)
    }

    /// The mass a unit's or building's row is loaded at (see UnitRecords::loaded_mass).
    pub fn loaded_mass(mass: i32, collision_radius: i32) -> i32 {
        UnitRecords::loaded_mass(mass, collision_radius)
    }

    /// The speed a unit's row is loaded at (see UnitRecords::loaded_speed).
    pub fn loaded_speed(speed: i32, stop_movement_after_ms: i32, wait_ms: i32) -> i32 {
        UnitRecords::loaded_speed(speed, stop_movement_after_ms, wait_ms)
    }
}
