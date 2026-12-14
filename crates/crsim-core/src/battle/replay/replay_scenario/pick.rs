// Native-derived.
//! A PickMode (DeckSelection Pick) battle's pick phase, as libg steps it (FUN_00e2f210 a step, FUN_00e553c8 a
//! pick command, FUN_00e2fab4 a pick). The first step draws a pool from the row's PickData sets on the battle
//! random (FUN_00e2e748); after an intro the sides take turns by PICK_MODE_COMPETITIVE_PATTERN, each turn a
//! pick command {spell: pool index} or, at its deadline, an auto-pick drawn on the battle random. A side's
//! k-th pick fills its deck slot k. The replay's ticks count the phase; the battle starts after it.

use std::sync::Arc;

use crsim_tables::JNode;
use crsim_tables::battle::data::game_tables::GameTables;

use super::draft::{DECK_SIZE, Drafted, card_named};
use super::plays::given_tick;
use super::{ReplayScenario, required};
use crate::battle::battle_random::BattleRandom;
use crate::battle::replay::scenario_error::{Scenario, ScenarioError};

/// 16.635's pick command {spell}: the walked PickMode replays' only command besides plays and emotes.
pub(super) const PICK: i32 = 172;
/// A pick row's player data holds the player's card collection.
pub(super) const COLLECTION_FIELD: &str = "cl";
const PICK_CARDS: &str = "pick_cards";
const SPELL_SETS: &str = "spell_sets";
const GLOBALS: &str = "globals";
const PATTERN: &str = "PICK_MODE_COMPETITIVE_PATTERN";
const TURN_MS: &str = "PICK_MODE_TURN_DURATION";
const GRACE_MS: &str = "DRAFT_PICK_GRACE_MS";
const MAX_CHAMPIONS: &str = "MAX_CHAMPIONS_IN_MEGADRAFT";
const CHAMPION: &str = "Champion";
const TICK_MS: i32 = 50;
/// The battle random's draws before the first step (native rng log c5cef48b; every PickMode native's tick-0 state).
const INIT_DRAWS: usize = 4;
/// libg's intro before the first turn (state 4, 3000 ms) and the pause after a pick (state 2, 1000 ms), in steps.
const INTRO: i32 = 60;
const AFTER_PICK: i32 = 20;
/// A command's pick runs before the step's timer, so its pause ends one step sooner than an auto-pick's.
const AFTER_COMMAND: i32 = AFTER_PICK - 1;
/// The battle's first tick is the step after the phase ends.
const BATTLE_AFTER_END: i32 = 1;
const CALLER: &str = "PickMode pool / auto-pick (libg FUN_00e2e748 / FUN_00e2f210)";

/// A pick command: t2, side, pool index and its field.
type PickCommand = (i32, usize, i32, String);
/// A refusal's feature and input.
type Rejected = (String, String);

struct Phase {
    pool: Vec<String>,
    champion: Vec<bool>,
    pattern: Vec<i32>,
    turn: i32,
    max_champions: usize,
    rng: BattleRandom,
    draws: Vec<i32>,
}

impl ReplayScenario {
    /// The pick phase's ticks and the picked decks, re-dealt side 0 first after the phase's draws.
    pub(super) fn read_pick(&mut self, scenario: JNode<'_>, accounts: &[[i32; 2]]) -> Scenario<(i32, Option<Drafted>)> {
        self.put(
            format!("battle.hbd[i].{COLLECTION_FIELD}"),
            "carried: the player's card collection; libg's auto-pick prefers it only on rows that level cards from \
             it, and PickMode's 46 walked auto-picks take no account of it",
        );
        if accounts.len() != 2 {
            self.refuse(format!("a pick phase of {} players, whose turns are not established", accounts.len()), "battle")?;
            return Ok((0, None));
        }
        let mut commands = Vec::new();
        for (index, command) in required(scenario, "cmd")?.elements().enumerate() {
            if required(command, "ct")?.as_int() != PICK {
                continue;
            }
            let field = format!("cmd[{index}]");
            let body = required(command, "c")?;
            self.only_fields(command, &field, &["ct", "c"])?;
            self.only_fields(body, &format!("{field}.c"), &["t", "t2", "idHi", "idLo", "spell"])?;
            given_tick(body, index as i32)?;
            let side = super::plays::side(body, &field, accounts)? as usize;
            commands.push((required(body, "t2")?.as_int(), side, required(body, "spell")?.as_int(), field));
        }
        commands.sort_by_key(|c| c.0);
        self.put(
            "cmd[].ct=172",
            "consumed: a pick {spell: pool index} on its side's turn; the first step draws the pool from the \
             PickData sets, a turn with no pick ends in an auto-pick, both on the battle random; a side's k-th \
             pick is its slot k; the battle starts the step after the last pick's pause, re-dealing side 0 first",
        );
        let seed = required(scenario, "rndSeed")?.as_int();
        let mut phase = match Phase::draw(&self.tables, &self.played_mode, seed) {
            Ok(phase) => phase,
            Err(ScenarioError::Unsupported(e)) => {
                self.refuse(e.feature, e.input)?;
                return Ok((0, None));
            }
            Err(other) => return Err(other),
        };
        let (picks, end) = match phase.turns(&commands) {
            Ok(done) => done,
            Err((feature, input)) => {
                self.refuse(feature, input)?;
                return Ok((0, None));
            }
        };
        let names: Vec<Vec<String>> =
            picks.iter().map(|deck| deck.iter().map(|&i| phase.pool[i].clone()).collect()).collect();
        self.check_drafted_plays(scenario, accounts, &names)?;
        let mut drafted = self.drafted_levels(names)?;
        drafted.deal_order = vec![0, 1];
        drafted.draws = phase.draws;
        Ok((end + BATTLE_AFTER_END, Some(drafted)))
    }
}

impl Phase {
    /// FUN_00e2e748: each PickData set shuffled, taking its PickCount cards not yet in the pool; then every set's
    /// cards shuffled as one list and popped from its end, up to twice the pool size, to fill it.
    fn draw(tables: &Arc<GameTables>, mode: &str, seed: i32) -> Scenario<Phase> {
        let row = tables.table("game_modes")?.row(mode)?;
        let picks = tables.table(PICK_CARDS)?.row(&row.string("PickData")?)?;
        if !row.bool("PickModeCompetitivePattern")? {
            return Err(ScenarioError::unsupported("a pick phase without the competitive pattern", "battle.gamemode"));
        }
        let globals = tables.table(GLOBALS)?;
        let number = |name: &str| -> Scenario<i32> { Ok(globals.row(name)?.int_value("NumberValue")?) };
        let mut rng = BattleRandom::new(seed);
        for _ in 0..INIT_DRAWS {
            rng.next(1, CALLER);
        }
        let mut phase = Phase {
            pool: Vec::new(),
            champion: Vec::new(),
            pattern: globals.row(PATTERN)?.ints("NumberArray")?,
            turn: (number(TURN_MS)? + number(GRACE_MS)?) / TICK_MS,
            max_champions: number(MAX_CHAMPIONS)? as usize,
            rng,
            draws: Vec::new(),
        };
        let (sets, counts) = (picks.strings("SpellSet")?, picks.ints("PickCount")?);
        let total = counts.iter().sum::<i32>() as usize;
        let mut every = Vec::new();
        for (set, &count) in sets.iter().zip(&counts) {
            let mut cards = tables.table(SPELL_SETS)?.row(set)?.strings("Spells")?;
            every.extend(cards.iter().cloned());
            phase.shuffle(&mut cards);
            let mut left = count;
            for card in cards {
                if !phase.pool.contains(&card) {
                    phase.pool.push(card);
                    left -= 1;
                    if left == 0 {
                        break;
                    }
                }
            }
        }
        phase.shuffle(&mut every);
        let mut tries = 0;
        while phase.pool.len() < total {
            tries += 1;
            if tries >= 2 * total {
                break;
            }
            let Some(card) = every.pop() else { break };
            if !phase.pool.contains(&card) {
                phase.pool.push(card);
            }
        }
        for card in &phase.pool {
            phase.champion.push(card_named(tables, card)?.string("Rarity")? == CHAMPION);
        }
        Ok(phase)
    }

    /// `for n = len..2: swap(n - 1, rng(n))`, each draw's bound kept for the match.
    fn shuffle<T>(&mut self, xs: &mut [T]) {
        for n in (2..=xs.len()).rev() {
            let j = self.rng.next(n as i32, CALLER) as usize;
            self.draws.push(n as i32);
            xs.swap(n - 1, j);
        }
    }

    /// Whether `side` may take pool index `index`: free, and no champion past MAX_CHAMPIONS_IN_MEGADRAFT.
    fn may_take(&self, decks: &[Vec<usize>], side: usize, index: usize) -> bool {
        let champions = decks[side].iter().filter(|&&i| self.champion[i]).count();
        !decks.iter().any(|d| d.contains(&index)) && !(self.champion[index] && champions >= self.max_champions)
    }

    /// The turns over the commands (t2, side, pool index, field) in order: each side's picks and the phase's last
    /// step. A command runs if it lands inside its side's turn (after the turn opens, by its deadline) on a card
    /// the side may take; at the deadline with none, the auto-pick takes the first such index of a shuffle.
    fn turns(&mut self, commands: &[PickCommand]) -> Result<(Vec<Vec<usize>>, i32), Rejected> {
        let mut decks: Vec<Vec<usize>> = vec![Vec::new(), Vec::new()];
        let mut next = commands.iter().peekable();
        let mut open = INTRO;
        for count in 0..2 * DECK_SIZE {
            let side = self.pattern[count % self.pattern.len()] as usize;
            let deadline = open + self.turn;
            match next.peek() {
                Some((t2, by, index, field)) if *t2 <= deadline => {
                    let index = *index as usize;
                    if *t2 <= open || *by != side || index >= self.pool.len() || !self.may_take(&decks, side, index) {
                        return Err(("a pick command the pick phase rejects".into(), format!("{field}.c")));
                    }
                    decks[side].push(index);
                    open = t2 + AFTER_COMMAND;
                    next.next();
                }
                _ => {
                    let mut order: Vec<usize> = (0..self.pool.len()).collect();
                    self.shuffle(&mut order);
                    let Some(&index) = order.iter().find(|&&i| self.may_take(&decks, side, i)) else {
                        return Err(("an auto-pick with no card to take".into(), "rndSeed".into()));
                    };
                    decks[side].push(index);
                    open = deadline + AFTER_PICK;
                }
            }
        }
        if let Some((_, _, _, field)) = next.next() {
            return Err(("a pick command after the pick phase".into(), format!("{field}.c")));
        }
        Ok((decks, open))
    }
}
