// Native-derived.
//! The 2v2 (TvT) view of a match: four players, sides 0 and 2 on team 0, sides 1 and 3 on team 1.
//! Each team's king pool is held by its primary king, the king of the side numbered as the team.
//! R1 and R3 are settled by crafted references (data/references/16.635.8-2v2-crafted).

use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::failure::{Built, Failure, check_argument};
use crate::battle::battle::STEP_MS;
use crate::battle::unit::world_entity::team;
use crate::pathfinding::grid_entities::EntityRef;

use super::{LadderMatch, LadderWorld};

/// The Players value of a 2v2 game mode row, and its player count.
pub const TEAM_VS_TEAM: &str = "TvT";
pub const TEAM_PLAYERS: usize = 4;

impl LadderMatch {
    // Native-derived.
    /// Two players, or four under a row whose Players is TvT.
    pub(super) fn check_player_count(records: &BattleRecords, game_mode: &str, players: usize) -> Built<()> {
        if players != TEAM_PLAYERS {
            return check_argument(players == 2, || "a match has two players".into());
        }
        let kind = records.game_mode_players(game_mode)?;
        if kind != TEAM_VS_TEAM {
            return Err(Failure::unsupported(format!(
                "four players under {game_mode}, whose Players is {kind}, not {TEAM_VS_TEAM}"
            )));
        }
        Ok(())
    }

    pub fn is_team_vs_team(&self) -> bool {
        self.player_count() as usize == TEAM_PLAYERS
    }

    /// The sides of a team's players, in side order.
    pub fn players_of(&self, of_team: i32) -> Vec<i32> {
        (0..self.player_count()).filter(|&side| team(side) == of_team).collect()
    }

    /// The side whose king holds the team's king pool.
    pub fn primary_side(of_team: i32) -> i32 {
        of_team
    }

    // Native-derived (R4).
    /// The start cooldown in ticks: the row's BattleStartCooldown, else the global, which in TvT is
    /// LOGIC_BATTLE_START_COOLDOWN_2V2.
    pub(super) fn start_cooldown_ticks(records: &BattleRecords, game_mode: &str, players: usize) -> Built<i32> {
        let own = records.battle_start_cooldown_ms(game_mode)?;
        if players != TEAM_PLAYERS {
            return Ok(own / STEP_MS);
        }
        // R4: 2v2 submits at 124/126/133 (202627, 201012, 20261129-021233) never reach the replay; 195453's at 143 runs.
        Ok(records.battle_start_cooldown_2v2_ms(game_mode)?.unwrap_or(own) / STEP_MS)
    }

    // Native-derived (R1).
    /// Whether a death payout reaches `side`, a player's side. R1: in TvT it pays that player alone,
    /// as do the collector's (its caller's gate) and death mana.
    pub fn pays(&self, side: i32) -> bool {
        // R1 (crafted 20261129-080008): a Golem piece's reward goes to its killer only (@663 side 3,
        // @785 side 1), and side 3's Collector to side 3 (@1607); team or primary payees diverge at 663.
        (0..self.player_count()).contains(&side)
    }

    /// A team's princess towers; in TvT both players' towers, in holder order.
    pub(super) fn princess_towers(w: &impl LadderWorld, of_team: i32) -> Vec<EntityRef> {
        let by_team = w.ladder().is_team_vs_team();
        let mut towers = Vec::new();
        for entity in w.live() {
            if let Some((_, true)) = w.tower_rows(entity) {
                let side = w.side(entity);
                if (by_team && team(side) == of_team) || (!by_team && side == of_team) {
                    towers.push(entity);
                }
            }
        }
        towers
    }

    // Native-derived (R2).
    /// Whether the fallen pool's circle (around the primary king) takes `entity` in TvT: the whole
    /// team's, keyed by team, not side, the partner's princess tower included. The partner king is
    /// passed over, its hit points being the pool's; the KingTowerMiddle falls to the caller's hit
    /// points test (it has none).
    pub(super) fn team_circled(w: &impl LadderWorld, entity: EntityRef, king_side: i32) -> bool {
        let side = w.side(entity);
        if team(side) != team(king_side) {
            return false;
        }
        // 20261128-202627: pool dies at 904; primary's MiniPekka (8303 off) goes at 915, the
        // partner's Knight (17576 off, unhurt) at 926, so the circle is team-wide around the primary.
        // R2: the partner princess (8276 off) goes at pool+11 like any unit: 020557@886, 023915@3511, 024454@3575.
        side == king_side || !matches!(w.tower_rows(entity), Some((true, _)))
    }
}
