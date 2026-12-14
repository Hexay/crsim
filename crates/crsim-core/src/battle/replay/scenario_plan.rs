//! What a scenario holds for the battle: seed, towers, decks, levels, slot flags, accounts, plays
//! and ability commands, the card level minimum, excluded evolutions, the hidden side and the
//! game mode.

use crate::battle::data::failure::{Built, check_argument};
use crate::battle::r#match::ladder_match::{GAME_MODE as LADDER_GAME_MODE, TEAM_PLAYERS};
use crate::battle::unit::standard1v1_battle::Towers;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScenarioPlan {
    pub seed: i32,
    pub towers: Vec<Towers>,
    pub decks: Vec<Vec<String>>,
    pub deck_levels: Vec<Vec<i32>>,
    pub slot_flags: Vec<Vec<i32>>,
    pub accounts: Vec<[i32; 2]>,
    /// None where a survey refused the arena.
    pub arenas: Vec<Option<String>>,
    pub player_data_choices: Vec<i32>,
    pub plays: Vec<Play>,
    pub abilities: Vec<Ability>,
    pub card_level_minimum: i32,
    pub excluded_evolutions: Vec<Vec<String>>,
    pub hidden_side: i32,
    /// The game mode row the battle is played under, whose timeline and start cooldown the match runs.
    pub game_mode: String,
    /// A clan-war battle, game mode type 7 (`BattleWorld::clan_war`).
    pub clan_war: bool,
    /// The replay ticks a draft ran before the battle's first step (0 for none; replay_scenario/draft.rs).
    pub draft_ticks: i32,
    /// The sides in the order the first step re-deals them after a draft; empty is side order.
    pub draft_deal_order: Vec<usize>,
    /// The bounds of the draws a pick phase makes on the battle random before that re-deal (replay_scenario/pick.rs).
    pub draft_draws: Vec<i32>,
    /// The replay's decks a draft replaced, whose flags the first deal reads; empty for none.
    pub own_decks: Vec<Vec<String>>,
    /// A best-of match (replay_scenario/best_of.rs): `decks` holds each side's decks end to end.
    pub best_of: Option<BestOfPlan>,
    /// An augment mode's selection commands (replay_scenario/augment.rs).
    pub augment_selections: Vec<AugmentSelection>,
}

/// A ct 163 selection: its ticks, side and candidate index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AugmentSelection {
    pub given_tick: i32,
    pub run_tick: i32,
    pub side: i32,
    pub index: i32,
}

/// A best-of match's per-deck towers (side, then deck), each side's decks it may pick, and its deck pick commands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BestOfPlan {
    pub towers: Vec<Vec<Towers>>,
    pub available: Vec<Vec<usize>>,
    pub picks: Vec<DeckPick>,
}

/// A deck pick command (ct 15): its replay step (t2), side and deck index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeckPick {
    pub step: i32,
    pub side: i32,
    pub deck: usize,
}

/// `ScenarioPlan.Play`: one card play, its item as packed and the repeated card or option it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Play {
    pub index: i32,
    pub given_tick: i32,
    pub run_tick: i32,
    pub side: i32,
    pub card: String,
    pub level: i32,
    pub x: i32,
    pub y: i32,
    pub item: i32,
    pub repeats: Option<Repeated>,
    pub option: Option<ScenarioPlanOption>,
    /// A play of the card an augment swapped in for `card`: that NewSpell, as `os` names it (replay_scenario/augment.rs).
    pub augmented: Option<String>,
}

/// `ScenarioPlan.Repeated`: the card a Mirror's play repeats, its data id and row name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repeated {
    pub id: i32,
    pub name: String,
}

/// `ScenarioPlan.Option`: the option a variant card's play is played as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScenarioPlanOption {
    pub index: i32,
    pub spell: String,
    pub cost: i32,
}

/// `ScenarioPlan.Ability`: one ability command naming a unit by its game object id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ability {
    pub index: i32,
    pub given_tick: i32,
    pub run_tick: i32,
    pub side: i32,
    pub object_id: i32,
}

impl ScenarioPlan {
    pub const NONE_HIDDEN: i32 = -1;

    /// `NONE_EXCLUDED`: two sides, none excluded.
    pub fn none_excluded() -> Vec<Vec<String>> {
        vec![Vec::new(), Vec::new()]
    }

    /// The canonical constructor.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        seed: i32,
        towers: Vec<Towers>,
        decks: Vec<Vec<String>>,
        deck_levels: Vec<Vec<i32>>,
        slot_flags: Vec<Vec<i32>>,
        accounts: Vec<[i32; 2]>,
        arenas: Vec<Option<String>>,
        player_data_choices: Vec<i32>,
        plays: Vec<Play>,
        abilities: Vec<Ability>,
        card_level_minimum: i32,
        excluded_evolutions: Vec<Vec<String>>,
        hidden_side: i32,
        game_mode: String,
    ) -> Built<Self> {
        let sides = excluded_evolutions.len();
        check_argument(sides == 2 || sides == TEAM_PLAYERS, || {
            format!("excluded evolutions of {sides} sides, not two")
        })?;
        Ok(ScenarioPlan {
            seed,
            towers,
            decks,
            deck_levels,
            slot_flags,
            accounts,
            arenas,
            player_data_choices,
            plays,
            abilities,
            card_level_minimum,
            excluded_evolutions,
            hidden_side,
            game_mode,
            clan_war: false,
            draft_ticks: 0,
            draft_deal_order: Vec::new(),
            draft_draws: Vec::new(),
            own_decks: Vec::new(),
            best_of: None,
            augment_selections: Vec::new(),
        })
    }

    /// The 13-argument constructor: a Ladder battle.
    #[allow(clippy::too_many_arguments)]
    pub fn ladder(
        seed: i32,
        towers: Vec<Towers>,
        decks: Vec<Vec<String>>,
        deck_levels: Vec<Vec<i32>>,
        slot_flags: Vec<Vec<i32>>,
        accounts: Vec<[i32; 2]>,
        arenas: Vec<Option<String>>,
        player_data_choices: Vec<i32>,
        plays: Vec<Play>,
        abilities: Vec<Ability>,
        card_level_minimum: i32,
        excluded_evolutions: Vec<Vec<String>>,
        hidden_side: i32,
    ) -> Built<Self> {
        Self::new(
            seed,
            towers,
            decks,
            deck_levels,
            slot_flags,
            accounts,
            arenas,
            player_data_choices,
            plays,
            abilities,
            card_level_minimum,
            excluded_evolutions,
            hidden_side,
            LADDER_GAME_MODE.to_owned(),
        )
    }

    /// The 12-argument constructor: no side hidden.
    #[allow(clippy::too_many_arguments)]
    pub fn unhidden(
        seed: i32,
        towers: Vec<Towers>,
        decks: Vec<Vec<String>>,
        deck_levels: Vec<Vec<i32>>,
        slot_flags: Vec<Vec<i32>>,
        accounts: Vec<[i32; 2]>,
        arenas: Vec<Option<String>>,
        player_data_choices: Vec<i32>,
        plays: Vec<Play>,
        abilities: Vec<Ability>,
        card_level_minimum: i32,
        excluded_evolutions: Vec<Vec<String>>,
    ) -> Built<Self> {
        Self::ladder(
            seed,
            towers,
            decks,
            deck_levels,
            slot_flags,
            accounts,
            arenas,
            player_data_choices,
            plays,
            abilities,
            card_level_minimum,
            excluded_evolutions,
            Self::NONE_HIDDEN,
        )
    }

    pub fn raised(&self, level: i32) -> i32 {
        if self.card_level_minimum >= 1 {
            level.max(self.card_level_minimum)
        } else {
            level
        }
    }

    pub fn raised_deck_levels(&self) -> Vec<Vec<i32>> {
        let mut raised = Vec::new();
        for levels in &self.deck_levels {
            let mut side = vec![0; levels.len()];
            for index in 0..levels.len() {
                side[index] = self.raised(levels[index]);
            }
            raised.push(side);
        }
        raised
    }

    pub fn raised_towers(&self) -> Vec<Towers> {
        let mut raised = Vec::new();
        for side in &self.towers {
            raised.push(Towers {
                spawn_group: side.spawn_group.clone(),
                king_level: side.king_level,
                level: self.raised(side.level),
            });
        }
        raised
    }
}
