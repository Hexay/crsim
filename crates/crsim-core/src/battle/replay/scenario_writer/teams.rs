// Native-derived: the inverse of replay_scenario/teams.rs.
//! ScenarioWriter's battle header: the Ladder header for two players, and for four (TvT) the game
//! mode row's own id, plt 2, the 2v2 map and towers, and under a Friendly mode the event header.

use super::{ScenarioWriter, header_int, players};
use crate::battle::data::failure::{Built, Failure};
use crate::battle::r#match::ladder_match::{GAME_MODE as LADDER_GAME_MODE, TEAM_PLAYERS, TEAM_VS_TEAM};
use crate::battle::replay::replay_format;
use crate::battle::replay::replay_scenario::{
    CARD_LEVEL_ADJUSTMENT, FRIENDLY, GAME_MODES, LADDER_LEVELS, PLAYERS, STANDARD_TILE_MAP,
    TEAM_PLAYER_TYPE, TEAM_SPAWN_GROUP, TEAM_TILE_MAP, ladder_header,
};
use crate::battle::replay::scenario_plan::ScenarioPlan;

const SPAWN_GROUP: &str = "SpawnGroup";

/// The tps a Friendly mode's event header is written with, 20261128-123411's.
const FRIENDLY_EVENT_TPS: i32 = 0;

/// The event id written under a Friendly mode, which the plan does not hold: te's "no event" value.
/// Gotcha: the reader carries it (no battle input), so it reads back as any id would.
const NO_EVENT_ID: i32 = -1;

/// The battle header fields the plan's players and game mode decide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BattleHeader {
    pub game_mode: i32,
    pub gmt: i32,
    pub plt: i32,
    pub tps: i32,
    pub te: i32,
    /// The event block's id, written under a Friendly mode only.
    pub event: Option<i32>,
    pub tile_map: &'static str,
    /// The support card column whose spawn group places a side's towers.
    pub spawn_group_column: &'static str,
}

impl ScenarioWriter {
    /// The header for the plan's players: the Ladder checks and header for two players.
    pub(super) fn battle_header(&self, plan: &ScenarioPlan) -> Built<BattleHeader> {
        let ladder = ladder_header();
        let mut header = BattleHeader {
            game_mode: 0,
            gmt: header_int(&ladder, "gmt"),
            plt: 1,
            tps: 1,
            te: -1,
            event: None,
            tile_map: STANDARD_TILE_MAP,
            spawn_group_column: SPAWN_GROUP,
        };
        let count = players(plan);
        if count != TEAM_PLAYERS {
            if count != 2 {
                return Err(Failure::unsupported(format!(
                    "a battle of {count} players, which a replay seats as two or {TEAM_PLAYERS}"
                )));
            }
            if plan.game_mode != LADDER_GAME_MODE {
                return Err(Failure::unsupported(format!(
                    "a battle of the game mode {}, whose header is not written",
                    plan.game_mode
                )));
            }
            header.game_mode = self.id_of(GAME_MODES, LADDER_GAME_MODE)?;
            return Ok(header);
        }
        let modes = self.tables.table(GAME_MODES)?;
        let mode = modes.row(&plan.game_mode)?;
        if !(mode.has(PLAYERS) && mode.string(PLAYERS)? == TEAM_VS_TEAM) {
            return Err(Failure::unsupported(format!(
                "a battle of {count} players under the game mode {}, whose {PLAYERS} is not {TEAM_VS_TEAM}",
                plan.game_mode
            )));
        }
        header.game_mode = super::rows::id(modes, mode);
        header.plt = TEAM_PLAYER_TYPE;
        header.tile_map = TEAM_TILE_MAP;
        header.spawn_group_column = TEAM_SPAWN_GROUP;
        let adjustment = mode.string(CARD_LEVEL_ADJUSTMENT)?;
        match adjustment.as_str() {
            LADDER_LEVELS => {}
            FRIENDLY => {
                header.gmt = replay_format::EVENT_GAME_MODE_TYPE.parse().expect("an int");
                header.tps = FRIENDLY_EVENT_TPS;
                header.te = NO_EVENT_ID;
                header.event = Some(NO_EVENT_ID);
            }
            _ => {
                return Err(Failure::unsupported(format!(
                    "a battle of the game mode {} under the card level adjustment {adjustment}, whose \
                     header is not written",
                    plan.game_mode
                )));
            }
        }
        Ok(header)
    }
}
