// Native-derived.
//! A round's arena and its deck pick phase: one chooser a side (libg FUN_00e253b4 a step, FUN_00e24f78 a pick).

use crate::battle::replay::replay_battle;
use crate::battle::replay::scenario_plan::ScenarioPlan;
use crate::battle::replay::scenario_error::{Scenario, ScenarioError};
use crate::battle::unit::standard1v1_battle::{Standard1v1Battle, Towers};

use super::BestOfRun;

const DECK_SIZE: usize = 8;
const CHEF_TOWERS: &str = "King_ChefTowers";
const STEP_MS: i32 = 50;

/// A side's deck chooser, as a reset (FUN_00e24db8) or the match's first step leaves it: waiting, no choice.
#[derive(Clone, Copy, Debug)]
pub(super) struct Chooser {
    picked: bool,
    timer: i32,
    choice: Option<usize>,
}

impl Chooser {
    pub(super) fn new() -> Self {
        Chooser { picked: false, timer: 0, choice: None }
    }

    pub(super) fn picked(&self) -> bool {
        self.picked
    }

    /// One step; true when the side's deck goes in now (its command's, or at the deadline the first unused).
    fn step(&mut self, pick_ms: i32) -> bool {
        let waiting = !self.picked && self.choice.is_none() && pick_ms - self.timer * STEP_MS > 0;
        let picks = !self.picked && !waiting;
        self.picked |= picks;
        self.timer += 1;
        picks
    }
}

impl BestOfRun {
    /// The round's arena before its picks (FUN_00e1d46c), dealt from each side's deck so far: its first for
    /// round one, then its last pick (native 20261130-201444: a Mirror deck's omit moves the rebuild's hand).
    /// Round one seeds the random and draws the player data; a later round carries the random on.
    pub(super) fn start_round(&mut self, first: bool) -> Scenario<()> {
        let decks = if first { [0; 2] } else { self.picked };
        self.round = self.round_plan(decks, None);
        let mut battle = Standard1v1Battle::kings_only(&self.tables, &self.round.raised_towers())?;
        if first {
            battle.world.random = self.battle.world.random.clone();
            replay_battle::start_match(&mut battle, &self.round)?;
        } else {
            battle.world.seed(self.plan.seed);
            battle.world.random = self.battle.world.random.clone();
            battle.world.clan_war = self.plan.clan_war;
            let round = &self.round;
            let words: Vec<i32> = round.accounts.iter().map(|account| account[1]).collect();
            battle.start_ladder_match_in_mode(
                &round.decks,
                &words,
                &round.slot_flags,
                &round.excluded_evolutions,
                &round.game_mode,
            )?;
        }
        let ladder = battle.world.ladder.as_mut().expect("the match started");
        ladder.play_best_of();
        if !first {
            ladder.carry_round(self.battle.ladder().expect("the match started"));
        }
        self.battle = battle;
        self.choosers = [Chooser::new(); 2];
        self.checked = 0;
        self.end_ms = 0;
        Ok(())
    }

    /// FUN_00e1d200(battle, 0) as a round ends: the choosers reset, elixir back to the start.
    pub(super) fn restart(&mut self) {
        self.choosers = [Chooser::new(); 2];
        self.battle.world.ladder.as_mut().expect("the match started").restart_elixir();
    }

    /// The step's deck pick commands, then each side's chooser; true once both decks are in. A command's t2
    /// counts the steps before the one it runs in, as a play's does.
    pub(super) fn picks(&mut self) -> Scenario<bool> {
        let picks = &self.plan.best_of.as_ref().expect("a best-of plan").picks;
        for pick in picks.iter().filter(|p| p.step + 1 == self.steps) {
            let side = pick.side as usize;
            if !self.choosers[side].picked() && !self.used[side][pick.deck] {
                self.choosers[side].choice = Some(pick.deck);
            }
        }
        for side in 0..2 {
            if self.choosers[side].step(self.pick_ms) {
                self.pick(side)?;
            }
        }
        Ok(self.choosers.iter().all(Chooser::picked))
    }

    /// A deck pick command due this step whose side is not choosing: the run's round ends left the replay's.
    pub(super) fn check_picks_land(&self) -> Scenario<()> {
        let picks = &self.plan.best_of.as_ref().expect("a best-of plan").picks;
        match picks.iter().find(|p| p.step + 1 == self.steps && self.choosers[p.side as usize].picked()) {
            Some(p) => Err(ScenarioError::unsupported(
                "diverged: a deck pick given while its side is not choosing",
                format!("side {} deck {} at step {}", p.side, p.deck, self.steps),
            )),
            None => Ok(()),
        }
    }

    fn pick(&mut self, side: usize) -> Scenario<()> {
        let deck = self.choosers[side].choice.unwrap_or_else(|| self.first_unused(side));
        self.used[side][deck] = true;
        self.picked[side] = deck;
        let cards = deck * DECK_SIZE..(deck + 1) * DECK_SIZE;
        let towers = self.deck_towers(side, deck);
        // 16.635's Chef is the rebuilt king's row, libg's comes with the pick (native 042859 round 2).
        if (self.round.towers[side].spawn_group == CHEF_TOWERS) != (towers.spawn_group == CHEF_TOWERS)
            && !Standard1v1Battle::summons_with_pick(&self.tables, CHEF_TOWERS)?
        {
            return Err(ScenarioError::unsupported(
                "a best-of deck pick that changes whether the side has a Royal Chef",
                format!("side {side} deck {deck} at step {}", self.steps),
            ));
        }
        let word = self.plan.accounts[side][1];
        let (names, flags) = (&self.plan.decks[side][cards.clone()], &self.plan.slot_flags[side][cards]);
        self.battle.pick_deck(&self.tables, side as i32, names, flags, &towers, word)?;
        Ok(())
    }

    /// The round's battle starts this step: its tick 0 is the step before, its plays in its ticks.
    pub(super) fn start_battle(&mut self) -> Scenario<()> {
        self.round = self.round_plan(self.picked, Some(self.steps - 1));
        self.queued = i32::MIN;
        let pick_steps = self.choosers.iter().map(|c| c.timer).max().unwrap_or(0);
        self.battle.world.ladder.as_mut().expect("the match started").start_after_picks(pick_steps);
        Ok(())
    }

    /// Queues the round's commands given up to the tick about to run: a later round's are not yet given, and a
    /// variant play resolves its deck slot as it is queued.
    pub(super) fn queue_given(&mut self) -> Scenario<()> {
        let upto = self.battle.battle.tick() + 2;
        replay_battle::queue_commands_given(&mut self.battle, &self.round, 0, self.queued..upto)?;
        self.queued = upto;
        Ok(())
    }

    fn first_unused(&self, side: usize) -> usize {
        self.used[side].iter().position(|used| !used).unwrap_or(0)
    }

    fn deck_towers(&self, side: usize, deck: usize) -> Towers {
        let towers = &self.plan.best_of.as_ref().expect("a best-of plan").towers[side][deck];
        Towers { level: self.plan.raised(towers.level), ..towers.clone() }
    }

    /// The plan of a round on `decks`: with its battle's tick 0 at replay step `offset`, the plays after it
    /// shifted into the round's ticks and numbered anew; with none, no plays.
    fn round_plan(&self, decks: [usize; 2], offset: Option<i32>) -> ScenarioPlan {
        let mut round = self.plan.clone();
        round.best_of = None;
        for side in 0..2 {
            let cards = decks[side] * DECK_SIZE..(decks[side] + 1) * DECK_SIZE;
            round.decks[side] = self.plan.decks[side][cards.clone()].to_vec();
            round.deck_levels[side] = self.plan.deck_levels[side][cards.clone()].to_vec();
            round.slot_flags[side] = self.plan.slot_flags[side][cards].to_vec();
            let towers = &self.plan.best_of.as_ref().expect("a best-of plan").towers[side][decks[side]];
            round.towers[side] = towers.clone();
        }
        let offset = offset.unwrap_or(i32::MAX);
        round.plays.retain(|p| p.run_tick > offset);
        round.abilities.retain(|a| a.run_tick > offset);
        let mut kept: Vec<i32> = round.plays.iter().map(|p| p.index).chain(round.abilities.iter().map(|a| a.index)).collect();
        kept.sort();
        let renumbered = |index: i32| kept.binary_search(&index).expect("a kept command") as i32;
        for p in &mut round.plays {
            (p.index, p.given_tick, p.run_tick) = (renumbered(p.index), p.given_tick - offset, p.run_tick - offset);
        }
        for a in &mut round.abilities {
            (a.index, a.given_tick, a.run_tick) = (renumbered(a.index), a.given_tick - offset, a.run_tick - offset);
        }
        round
    }
}
