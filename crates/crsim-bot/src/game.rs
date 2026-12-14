use std::sync::Arc;

use crsim_core::battle::r#match::ladder_match::{LadderMatch, LadderWorld};
use crsim_core::battle::r#match::match_card::MatchCard;
use crsim_core::battle::r#match::match_side::MatchSide;
use crsim_core::battle::unit::player_commands::{Giving, PlayerCommands};
use crsim_core::battle::unit::standard1v1_battle::{PRINCESS_TOWERS, Standard1v1Battle, Towers};
use crsim_core::pathfinding::grid::tile_map::CELL_UNITS;
use crsim_tables::battle::data::game_tables::GameTables;

pub const TICKS_PER_SECOND: i32 = 20;

/// A play: hand slot and arena point in world units. The battle snaps it to the nearest legal tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deploy {
    pub slot: i32,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tower {
    pub side: i32,
    pub king: bool,
    pub hp: i32,
    pub max_hp: i32,
    pub x: i32,
    pub y: i32,
}

/// A Ladder 1v1 match as a bot sees and drives it. Clone forks it.
#[derive(Clone)]
pub struct Game {
    pub battle: Standard1v1Battle,
    commands: PlayerCommands,
    /// Play level per side and deck index.
    levels: [Vec<i32>; 2],
    plays: u32,
    /// Deck index of each given play, per side, in order: what the other side has seen revealed.
    played: [Vec<i32>; 2],
}

impl Game {
    /// LadderEnv.reset's setup: both sides on princess towers at `level`, every card at `level`.
    pub fn ladder(tables: &Arc<GameTables>, decks: &[Vec<String>; 2], seed: i32, level: i32) -> Result<Self, String> {
        let towers = Towers { spawn_group: PRINCESS_TOWERS.to_owned(), king_level: level, level };
        let mut battle = Standard1v1Battle::new(tables, &[towers.clone(), towers], true).map_err(|e| format!("{e:?}"))?;
        battle.world.seed(seed);
        battle.add_player_data(1);
        battle.add_player_data(1);
        battle.start_ladder_match_plain(decks, [0, 0]).map_err(|e| format!("{e:?}"))?;
        let levels = [vec![level; decks[0].len()], vec![level; decks[1].len()]];
        Ok(Self::wrap(battle, levels, [Vec::new(), Vec::new()]))
    }

    /// A battle built elsewhere (the live shadow), with its plays' levels and the deck indices already played.
    pub fn wrap(battle: Standard1v1Battle, levels: [Vec<i32>; 2], played: [Vec<i32>; 2]) -> Self {
        let commands = PlayerCommands::new(&battle);
        Game { battle, commands, levels, plays: 0, played }
    }

    pub fn tick(&self) -> i32 {
        self.battle.battle.tick()
    }

    pub fn step(&mut self) {
        self.battle.step();
    }

    pub fn is_over(&mut self) -> bool {
        self.battle.is_over()
    }

    fn ladder_match(&self) -> &LadderMatch {
        self.battle.ladder().expect("a ladder match")
    }

    pub fn side(&self, side: i32) -> &MatchSide {
        self.ladder_match().side(side)
    }

    /// Whole elixir left after the plays `side` has given but that haven't run yet.
    pub fn free_elixir(&self, side: i32) -> i32 {
        self.side(side).whole_elixir() - self.commands.promised(&self.battle, side)
    }

    /// The match is decided (its end timer runs); plays are refused from here.
    pub fn decided(&self) -> bool {
        let ladder = self.ladder_match();
        ladder.is_ended() || ladder.end_timer_ms() > 0
    }

    /// Deck index per hand slot, -1 for an empty slot.
    pub fn hand(&self, side: i32) -> [i32; 4] {
        self.side(side).hand.slots()
    }

    pub fn card(&self, side: i32, deck_index: i32) -> &MatchCard {
        &self.side(side).deck()[deck_index as usize]
    }

    /// The hand card in `slot`, unless the slot is empty or its card's play is still pending.
    pub fn playable(&self, side: i32, slot: i32) -> Option<&MatchCard> {
        let index = self.hand(side)[slot as usize];
        (index >= 0 && !self.commands.is_pending(&self.battle, side, index)).then(|| self.card(side, index))
    }

    pub fn arena_size(&self) -> (i32, i32) {
        let map = self.battle.world.tile_map;
        (map.width() * CELL_UNITS, map.height_units())
    }

    /// Maps y between the bottom side's frame and `side`'s (an involution): side 0 is the bottom.
    pub fn mirror_y(&self, side: i32, y: i32) -> i32 {
        if side == 0 { y } else { self.arena_size().1 - 1 - y }
    }

    pub fn towers(&self) -> Vec<Tower> {
        let w = &self.battle.world;
        w.live()
            .into_iter()
            .filter_map(|e| {
                let (king, _) = w.tower_rows(e)?;
                let (x, y) = w.position(e);
                let hp = w.world_entity(e)?.hit_points.as_ref().map_or((0, 1), |h| (h.hit_points, h.maximum));
                Some(Tower { side: w.side(e), king, hp: hp.0, max_hp: hp.1, x, y })
            })
            .collect()
    }

    /// Gives a play; a given one is recorded in `played`.
    pub fn deploy(&mut self, side: i32, d: Deploy) -> Giving {
        self.plays += 1;
        let name = format!("bot{side}_{}", self.plays);
        let deck_index = self.hand(side)[d.slot as usize];
        let level = self.levels[side as usize].get(deck_index.max(0) as usize).copied().unwrap_or(1);
        let given = self.commands.play_card(&mut self.battle, side, d.slot, level, d.x, d.y, &name);
        if given.given() {
            self.played[side as usize].push(deck_index);
        }
        given
    }

    pub fn played(&self, side: i32) -> &[i32] {
        &self.played[side as usize]
    }

    pub fn redealable(&self, side: i32, index: i32) -> bool {
        self.battle.redealable(side, index)
    }

    /// Deals new cards into `side`'s never-played deck slots (`indices`): a determinization of a hidden deck.
    pub fn replace_unplayed(&mut self, side: i32, indices: &[i32], cards: &[String]) {
        self.battle.replace_unplayed_cards(side, indices, cards);
    }

    pub fn crowns(&mut self, side: i32) -> i32 {
        LadderMatch::crowns(&mut self.battle.world, side)
    }

    /// -1 for a draw.
    pub fn winner(&self) -> i32 {
        self.ladder_match().winner()
    }
}
