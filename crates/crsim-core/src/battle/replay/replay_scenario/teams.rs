// Native-derived.
//! ReplayScenario's 2v2 (TvT) reading: four decks, avatars and players' data under a game mode row
//! whose Players is TvT, the 2v2 map, the team header, and the towers' 2v2 spawn group.

use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::GameRow;

use super::ReplayScenario;
use crate::battle::r#match::ladder_match::{TEAM_PLAYERS, TEAM_VS_TEAM};
use crate::battle::replay::json_text::json_text;
use crate::battle::replay::scenario_error::Scenario;

pub const PLAYERS: &str = "Players";
pub const TEAM_TILE_MAP: &str = "tilemaps/tilemap_2v2.csv";
/// The tower selection column a 2v2 battle places its towers from.
pub const TEAM_SPAWN_GROUP: &str = "SpawnGroup2v2";
/// The fields beyond deck0/1 and avatar0/1 a 2v2 battle holds.
pub const TEAM_FIELDS: [&str; 4] = ["deck2", "avatar2", "deck3", "avatar3"];
/// 20261128-123411 (TeamVsTeam under its event): plt 2; gmt as a 1v1 event battle's.
pub const TEAM_PLAYER_TYPE: i32 = 2;
const TEAM_SCORES: [&str; 2] = ["t1s", "t2s"];

impl ReplayScenario {
    /// Seats the battle's players before its fields are checked: four under a TvT row whose battle
    /// lists deck2, else two. A game mode that names no row seats two; `game_mode` refuses it.
    pub(super) fn seat_players(&mut self, battle: JNode<'_>) -> Scenario<()> {
        self.players = 2;
        let Some(id) = battle.get("gamemode").filter(|id| id.is_int()) else {
            return Ok(());
        };
        let tables = std::sync::Arc::clone(&self.tables);
        let Some(mode) = Self::find_in(&tables, id.as_int())? else {
            return Ok(());
        };
        let team = mode.has(PLAYERS) && mode.string(PLAYERS)? == TEAM_VS_TEAM;
        if team && battle.has("deck2") {
            self.players = TEAM_PLAYERS;
        }
        Ok(())
    }

    /// translate's known battle fields beyond the 1v1 ones.
    pub(super) fn team_fields(&self) -> &'static [&'static str] {
        if self.team_vs_team() { &TEAM_FIELDS } else { &[] }
    }

    pub(super) fn team_vs_team(&self) -> bool {
        self.players == TEAM_PLAYERS
    }

    /// Gotcha: 2v2 headers carry t1s/t2s values other than 0 (t1s=1 in 20261128-195453 and -201012,
    /// 0 in the other four), so in TvT they are carried, not pinned; the byte-exact runs of those
    /// recordings are what holds them to no battle input.
    pub(super) fn carries_team_score(&mut self, battle: JNode<'_>, field: &str) -> Scenario<bool> {
        if !self.team_vs_team() || !TEAM_SCORES.contains(&field) {
            return Ok(false);
        }
        let value = super::required(battle, field)?;
        if !value.is_int() {
            self.refuse(format!("a 2v2 {field} that is not a number"), format!("{field}={}", json_text(value)))?;
        }
        self.put(field, "carried: the 2v2 header's team score, no battle input");
        Ok(true)
    }

    /// The account each command names must pick one side: no two avatars may share it.
    pub(super) fn shared_account(accounts: &[[i32; 2]]) -> bool {
        accounts.iter().enumerate().any(|(i, a)| accounts[i + 1..].contains(a))
    }

    /// The 2v2 towers: the selection's 2v2 spawn group (the selection is one of the built ones).
    pub(super) fn team_spawn_group(&self, card: &GameRow) -> Scenario<String> {
        Ok(card.string(TEAM_SPAWN_GROUP)?)
    }
}
