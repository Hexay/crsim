//! Native-derived: a tower selection's SummonerAction. Client 17.456 moved the Chef's cooking from the
//! ChefTowerKing building's starting group (KingTower_StartingGroup, ChefTower_CookingAction; 0, 0)
//! to support_cards King_ChefTowers.SummonerAction, its spawn group's king now a plain KingTower.
//! The king runs it right after its own starting action, as the 16.635 group did.

use crsim_tables::battle::data::game_tables::GameTables;

use crate::battle::data::failure::Built;
use crate::pathfinding::grid_entities::EntityRef;

use super::super::battle_world::BattleWorld;
use super::super::tower_entity;

const SUPPORT_CARDS: &str = "support_cards";
const SUMMONER_ACTION: &str = "SummonerAction";
const SPAWN_GROUP_COLUMNS: [&str; 2] = ["SpawnGroup", "SpawnGroup2v2"];

/// The SummonerAction of the support card whose spawn group is `spawn_group`, if it sets one.
pub(super) fn summoner_action(tables: &GameTables, spawn_group: &str) -> Built<Option<String>> {
    let table = tables.table(SUPPORT_CARDS)?;
    for row in table.rows() {
        let Some(action) = row.value(SUMMONER_ACTION).filter(|v| v.is_textual()).map(|v| v.as_text()) else {
            continue;
        };
        for column in SPAWN_GROUP_COLUMNS {
            if row.value(column).is_some_and(|v| v.is_textual() && v.as_text() == spawn_group) {
                return Ok(Some(action));
            }
        }
    }
    Ok(None)
}

/// Starts the king's summoner action, if its spawn group's support card sets one.
pub(super) fn start_king(world: &mut BattleWorld, tables: &GameTables, king: EntityRef, spawn_group: &str) -> Built<()> {
    if let Some(action) = summoner_action(tables, spawn_group)? {
        tower_entity::start(world, king, &action);
    }
    Ok(())
}
