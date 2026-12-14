//! ReplayScenario's battle location: the row whose map the battle plays on.

use std::sync::Arc;

use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_tables::GameTables;

use super::constants::*;
use super::{ReplayScenario, required};
use crate::battle::replay::json_text::json_text_or_null;
use crate::battle::replay::scenario_error::Scenario;
use crate::battle::unit::standard1v1_battle;

const TOUCHDOWN_TILE_MAP: &str = "tilemaps/tilemap_touchdown.csv";
const TOUCHDOWN_TEAM_TILE_MAP: &str = "tilemaps/tilemap_touchdown_2v2.csv";
const LOCATIONS_TABLE: i32 = 15;

impl ReplayScenario {
    pub(super) fn location(&mut self, battle: JNode<'_>) -> Scenario<()> {
        let tables = Arc::clone(&self.tables);
        let location = self.location_row(&tables, battle)?;
        let tile_map = location.string("TileDataFileName")?;
        let touchdown = standard1v1_battle::is_touchdown(&tables, &self.played_mode)?;
        let expected = match (self.team_vs_team(), touchdown) {
            (true, true) => TOUCHDOWN_TEAM_TILE_MAP,
            (true, false) => super::teams::TEAM_TILE_MAP,
            (false, true) => TOUCHDOWN_TILE_MAP,
            (false, false) => STANDARD_TILE_MAP,
        };
        if tile_map != expected {
            self.refuse(
                format!("the map {tile_map} of location {}", location.name()),
                format!("battle.location={}", json_text_or_null(battle.get("location"))),
            )?;
        }
        self.put(
            "battle.location",
            format!(
                "consumed: the location row, whose map must be {expected}, the bundled \
                 standard arena"
            ),
        );
        Ok(())
    }

    /// Since 2026-12-07 a seasonal arena's battles carry a location id of no table (1473399674 on
    /// SeasonalArenas_202612_Arena1); with the arena row's own location 1499/1500 walked battles end in band.
    fn location_row<'t>(&self, tables: &'t GameTables, battle: JNode<'_>) -> Scenario<&'t GameRow> {
        let id = required(battle, "location")?.as_int();
        if id / IDS_PER_TABLE == LOCATIONS_TABLE {
            return self.row(tables, id, "battle.location");
        }
        let arena = self.row(tables, required(battle, "arena")?.as_int(), "battle.arena")?;
        let column = if self.team_vs_team() { "TeamVsTeamLocation" } else { "PvpLocation" };
        let name = arena.string(column)?;
        Ok(tables.table("locations")?.row(&name)?)
    }
}
