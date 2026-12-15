//! The units and buildings of the battle, built from the characters and buildings tables, and
//! their abilities. Split: `unit_records/columns.rs` (the column
//! classifications), `build.rs` (buildUnit), `unmodelled.rs` (the unmodelled-column checks, sight
//! clip), `sequence.rs` (the attack sequence) and `ability.rs` (champion, ability, starting
//! action). Its facade methods are in `battle_records/units.rs`.

mod ability;
mod build;
mod columns;
mod sequence;
mod unmodelled;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use rustc_hash::FxBuildHasher;

use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_tables::GameTables;

use super::battle_records::BattleRecords;
use super::failure::{Built, Failure};
use crate::battle::unit::unit_data::UnitData;

const CHARACTERS: &str = "characters";

const BUILDINGS: &str = "buildings";

const CHARACTER_ABILITIES: &str = "character_abilities";

#[derive(Debug, Default)]
pub struct UnitRecords {
    /// Each unit row built so far, by name; a failed build is not kept. Lookup only (fast hasher).
    units: Mutex<HashMap<String, Arc<UnitData>, FxBuildHasher>>,
}

impl UnitRecords {
    pub fn new() -> Self {
        UnitRecords::default()
    }

    /// A unit or a building as the battle reads it, from the characters table or, for a
    /// building, the buildings table.
    pub fn unit(&self, records: &BattleRecords, name: &str) -> Built<Arc<UnitData>> {
        if let Some(known) = self.units.lock().expect("units poisoned").get(name) {
            return Ok(Arc::clone(known));
        }
        // Gotcha: the lock is not held across the build, which asks the facade for other records.
        let built = Arc::new(build::build_unit(records, name)?);
        self.units
            .lock()
            .expect("units poisoned")
            .insert(name.to_owned(), Arc::clone(&built));
        Ok(built)
    }

    /// The global id of the character or building row of that name, characters first; None for
    /// a name that is neither.
    pub fn unit_global_id(&self, tables: &GameTables, name: &str) -> Built<Option<i32>> {
        for table in [CHARACTERS, BUILDINGS] {
            let rows = tables.table(table)?;
            if rows.has(name) {
                return Ok(Some(global_id(rows.row(name)?)?));
            }
        }
        Ok(None)
    }

    /// The mass a unit's or building's row is loaded at: a row that writes none is given
    /// `(r*r /u 250) * r / 62500`, then every mass is held to 1..=20.
    pub fn loaded_mass(mass: i32, collision_radius: i32) -> i32 {
        let mut loaded = mass;
        if loaded == 0 {
            let square_over_250 =
                ((collision_radius.wrapping_mul(collision_radius) as u32) / 250) as i32;
            loaded = square_over_250 * collision_radius / 62500;
        }
        loaded.clamp(1, 20)
    }

    /// The speed a unit's row is loaded at: a row with a walk time has its Speed raised by
    /// (wait + walk) / walk, in thousandths, truncated twice.
    pub fn loaded_speed(speed: i32, stop_movement_after_ms: i32, wait_ms: i32) -> i32 {
        if stop_movement_after_ms < 1 {
            return speed;
        }
        let ratio = (wait_ms + stop_movement_after_ms) * 1000 / stop_movement_after_ms;
        ratio * speed / 1000
    }
}

/// The row's global id; an IllegalState failure for a row that carries none.
fn global_id(row: &GameRow) -> Built<i32> {
    row.global_id_opt()
        .ok_or_else(|| Failure::State(format!("the row {} carries no global id", row.name())))
}

fn unit_row<'a>(tables: &'a GameTables, name: &str) -> Built<&'a GameRow> {
    for table in [CHARACTERS, BUILDINGS] {
        let rows = tables.table(table)?;
        if rows.has(name) {
            return Ok(rows.row(name)?);
        }
    }
    Err(Failure::argument(format!(
        "the game tables have no unit {name}"
    )))
}
