// Native-derived.
//! A best-of match as libg's battle driver plays it (FUN_011d1784 a call, FUN_011d1f90 a round's end): rounds on
//! one battle random, each on an arena rebuilt with the kings alone after a deck pick phase. `drive` is one
//! driver call; it says how many trace frames the native recorder leaves for it.

mod round;

use std::sync::Arc;

use crsim_tables::battle::data::game_tables::GameTables;

use super::replay_battle;
use super::replay_scenario::BEST_OF_DECKS;
use super::scenario_plan::ScenarioPlan;
use super::scenario_error::Scenario;
use crate::battle::r#match::ladder_match::LadderMatch;
use crate::battle::unit::standard1v1_battle::Standard1v1Battle;
use round::Chooser;

/// libg's round end (driver +0x1fc): the field is cleared, with a step after each clearing, until 1000 ms;
/// the next round's pick phase starts at 5001 ms.
const CLEARING_UNTIL_MS: i32 = 1000;
const ROUND_END_MS: i32 = 5001;
/// From the pick phase's start to the arena's rebuild (driver +0x200, counted down a call).
const REBUILD_MS: i32 = 1500;
const CALL_MS: i32 = 50;

pub enum Driven {
    /// The call stepped; the native trace holds this many frames of the state it left (0 to 2).
    Frames(u32),
    /// The match is over: the call returned without a step.
    Over,
}

pub struct BestOfRun {
    tables: Arc<GameTables>,
    plan: ScenarioPlan,
    pub battle: Standard1v1Battle,
    /// The round's decks, and its plays in the round's ticks once its picks are in.
    round: ScenarioPlan,
    choosers: [Chooser; 2],
    picked: [usize; 2],
    used: [[bool; BEST_OF_DECKS]; 2],
    pick_ms: i32,
    steps: i32,
    checked: usize,
    /// The given ticks below which the round's commands are queued.
    queued: i32,
    end_ms: i32,
    rebuild_ms: i32,
    rounds: i32,
    wins: [i32; 2],
    won: bool,
    last_zero: bool,
    pre_done: bool,
    /// This driver call has stepped the arena.
    stepped: bool,
}

impl BestOfRun {
    /// The match at its first frame, replay step 1: round one's arena after the match's first STEP, which steps
    /// the choosers (native 20261130-204813: round one's auto picks land a step late otherwise). `keep_draws`
    /// keeps the draw log.
    pub fn new(tables: &Arc<GameTables>, plan: &ScenarioPlan, keep_draws: bool) -> Scenario<Self> {
        let records = crate::battle::data::battle_records::BattleRecords::new(Arc::clone(tables));
        let pick_ms = records.global_number("DECK_PICK_TOTAL_TIME_SECONDS")? * 1000;
        let available = &plan.best_of.as_ref().expect("a best-of plan").available;
        let used = [0, 1].map(|side: usize| std::array::from_fn(|deck| !available[side].contains(&deck)));
        let mut run = BestOfRun {
            tables: Arc::clone(tables),
            plan: plan.clone(),
            battle: Standard1v1Battle::kings_only(tables, &plan.raised_towers())?,
            round: plan.clone(),
            choosers: [Chooser::new(); 2],
            picked: [0; 2],
            used,
            pick_ms,
            steps: 1,
            checked: 0,
            queued: i32::MIN,
            end_ms: 0,
            rebuild_ms: 0,
            rounds: 0,
            wins: [0; 2],
            won: false,
            last_zero: true,
            pre_done: true,
            stepped: false,
        };
        if keep_draws {
            run.battle.world.random.keep_draws();
        }
        run.start_round(true)?;
        run.picks()?;
        Ok(run)
    }

    /// The replay steps run: one a driver call that steps (the round end's clearing steps not counted).
    pub fn steps(&self) -> i32 {
        self.steps
    }

    pub fn drive(&mut self) -> Scenario<Driven> {
        self.stepped = false;
        if self.over() {
            self.round_end()?;
            if self.end_shown() {
                return Ok(Driven::Over);
            }
        }
        self.rebuild_ms -= CALL_MS;
        if self.rebuild_ms == 0 {
            self.start_round(false)?;
        }
        let mut frames = 0;
        if self.battle.battle.tick() == 0 && !self.pre_done {
            frames += 1;
            self.pre_done = true;
        }
        let tiebreak_ms = self.battle.ladder().map_or(0, |l| l.tiebreak_ms());
        self.step()?;
        // A round the tiebreaker's drain decides is over from the next call (natives 050015, 051223, 053735).
        let drained = self.battle.ladder().is_some_and(|l| l.tiebreak_ms() != tiebreak_ms);
        if !drained && self.over() {
            self.round_end()?;
        }
        let zero = self.battle.battle.tick() == 0;
        if !(zero && self.last_zero) {
            frames += 1;
            self.last_zero = zero;
        }
        if !zero {
            self.pre_done = false;
        }
        Ok(Driven::Frames(frames))
    }

    /// The round's arena has stepped and its round is over (FUN_00e115dc).
    fn over(&mut self) -> bool {
        self.battle.battle.tick() > 0 && LadderMatch::round_over(&mut self.battle.world)
    }

    /// FUN_00e10c70 under BestOfGame: the match's end timer has passed 999 ms.
    fn end_shown(&self) -> bool {
        let ladder = self.battle.ladder().expect("the match started");
        ladder.is_ended() && ladder.end_timer_ms() > 999
    }

    /// One STEP (FUN_00e0f3c8): the pick phase's commands and choosers, then the arena once every deck is in.
    fn step(&mut self) -> Scenario<()> {
        self.steps += 1;
        self.check_picks_land()?;
        if self.choosers.iter().any(|c| !c.picked()) {
            if !self.picks()? {
                return Ok(());
            }
            self.start_battle()?;
        }
        self.world_step()
    }

    /// A STEP of the arena. The timeline's clock moves once a driver call, at its first STEP.
    fn world_step(&mut self) -> Scenario<()> {
        if self.stepped {
            self.battle.world.ladder.as_mut().expect("the match started").timeline.hold_step();
        }
        self.stepped = true;
        self.queue_given()?;
        self.battle.step();
        self.checked = replay_battle::check_items(&self.battle, &self.round, self.checked)?;
        Ok(())
    }

    /// FUN_011d1f90 under BestOfGame, called before and after each STEP once the round is over.
    fn round_end(&mut self) -> Scenario<()> {
        if self.won {
            self.finish();
            return Ok(());
        }
        if self.end_ms == 0 {
            if self.rounds > 2 {
                self.finish();
                return Ok(());
            }
            let winner = LadderMatch::round_winner(&mut self.battle.world);
            self.rounds += 1;
            if winner >= 0 {
                self.wins[winner as usize] += 1;
            }
        }
        // A STEP but not a replay step: the replay counts driver calls (natives 201444, 202047).
        if self.end_ms < CLEARING_UNTIL_MS && LadderMatch::clear_round(&mut self.battle.world) > 0 {
            self.world_step()?;
        }
        if self.end_ms < ROUND_END_MS {
            self.end_ms += CALL_MS;
            return Ok(());
        }
        if self.wins.iter().all(|&w| w < 2) {
            self.restart();
            if self.rebuild_ms < 0 {
                self.rebuild_ms = REBUILD_MS;
            }
        } else {
            self.finish();
            self.won = true;
        }
        Ok(())
    }

    fn finish(&mut self) {
        let winner = if self.wins[0] > self.wins[1] {
            0
        } else if self.wins[1] > self.wins[0] {
            1
        } else {
            -1
        };
        LadderMatch::end_best_of(&mut self.battle.world, winner);
    }
}
