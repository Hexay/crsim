//! ScenarioWriter's row lookups: each side's arena checked, the standard location, the deck and
//! repeated card rows, and a row's data id.

use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_table::GameTable;

use super::{ARENAS, DECK_CARD_TABLES, LOCATIONS, REPEATED_CARD_TABLES, ScenarioWriter};
use crate::battle::data::failure::{Built, Failure};
use crate::battle::replay::replay_scenario::IDS_PER_TABLE;

impl ScenarioWriter {
    /// `arenas(arenas)`: one name per side, `sides` of them, each a row of the arenas table.
    pub(super) fn arenas(&self, arenas: &[Option<String>], sides: usize) -> Built<Vec<Option<String>>> {
        if arenas.len() != sides {
            return Err(Failure::argument(format!(
                "no arena named for each side ({} named): a replay's avatar names its player's \
                 arena, a row of the {ARENAS} table, which the battle does not hold, so the caller \
                 names it",
                arenas.len()
            )));
        }
        let version = self.tables.version();
        if !self.tables.table_names().iter().any(|name| name == ARENAS) {
            return Err(Failure::unsupported(format!(
                "the tables of data version {version} hold no {ARENAS} table, whose row a replay's \
                 avatar names"
            )));
        }
        for (side, name) in arenas.iter().enumerate() {
            let Some(name) = name else {
                return Err(Failure::argument(format!(
                    "no arena named for side {side}: a replay's avatar names its player's arena, a \
                     row of the {ARENAS} table"
                )));
            };
            if !self.tables.table(ARENAS)?.has(name) {
                return Err(Failure::argument(format!(
                    "side {side}'s arena {name} is no row of the {ARENAS} table of data version \
                     {version}"
                )));
            }
        }
        Ok(arenas.to_vec())
    }

    /// `arenaId(arenas, side)`: the plan's arenas checked against its `sides` players.
    pub(super) fn arena_id(&self, arenas: &[Option<String>], sides: usize, side: usize) -> Built<i32> {
        let checked = self.arenas(arenas, sides)?;
        let name = checked[side].as_deref().expect("arenas refuses a side with none");
        self.id_of(ARENAS, name)
    }

    /// `standardLocation()`, on `tile_map`: the standard map for two players, the 2v2 one for four.
    pub(super) fn location_on(&self, tile_map: &str) -> Built<i32> {
        let locations = self.tables.table(LOCATIONS)?;
        for row in locations.rows() {
            if row.string("TileDataFileName")? == tile_map {
                return Ok(id(locations, row));
            }
        }
        Err(Failure::unsupported(format!("no location of the tables is on the map {tile_map}")))
    }

    pub(super) fn deck_card(&self, name: &str) -> Built<&GameRow> {
        for table in DECK_CARD_TABLES {
            let table = self.tables.table(table)?;
            if table.has(name) {
                return Ok(table.row(name)?);
            }
        }
        Err(Failure::argument(format!("no deck card row {name}")))
    }

    pub(super) fn repeated_id(&self, name: &str) -> Built<i32> {
        let names = self.tables.table_names();
        for table in DECK_CARD_TABLES.iter().chain(REPEATED_CARD_TABLES.iter()) {
            if names.iter().any(|n| n == table) && self.tables.table(table)?.has(name) {
                let table = self.tables.table(table)?;
                return Ok(id(table, table.row(name)?));
            }
        }
        Err(Failure::argument(format!("no card row {name}")))
    }

    pub(super) fn deck_card_id(&self, name: &str) -> Built<i32> {
        for table in DECK_CARD_TABLES {
            let table = self.tables.table(table)?;
            if table.has(name) {
                return Ok(id(table, table.row(name)?));
            }
        }
        Err(Failure::argument(format!("no deck card row {name}")))
    }

    /// `id(table, row)` by the row's name.
    pub(super) fn id_of(&self, table: &str, row: &str) -> Built<i32> {
        let table = self.tables.table(table)?;
        Ok(id(table, table.row(row)?))
    }
}

/// A row's data id: its table's id times a million plus its index.
pub(super) fn id(table: &GameTable, row: &GameRow) -> i32 {
    table.id().parse::<i32>().expect("a table id is an int") * IDS_PER_TABLE + row.index()
}
