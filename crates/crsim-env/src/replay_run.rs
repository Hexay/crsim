//! ReplayLabeller.Run without the labels: a replay's commands given through an env decision by
//! decision, each as the player's commands give it where they can, else queued as recorded.
//! `start` is `ReplayLabeller.start` (an env running at a decision mid-replay); crsim-label
//! builds `label()` on `Run` and `Hooks`.

use std::collections::BTreeMap;
use std::sync::Arc;

use crsim_core::battle::deploy::deploy_card::DeployCard;
use crsim_core::battle::replay::replay_battle;
use crsim_core::battle::replay::replay_scenario::ReplayScenario;
use crsim_core::battle::replay::scenario_plan::{Ability, Play, ScenarioPlan};
use crsim_core::battle::replay::scenario_shape::ScenarioShape;
use crsim_core::battle::replay::scenario_error::ScenarioError;
use crsim_tables::jnode::JNode;
use serde_json::Value;

mod give;
pub use give::{hand_slot, search_card};

use crate::fault::{self, CoreFailure};
use crate::ladder::{LadderEnv, Shared};
use crate::out::Buffers;

#[derive(Clone, Debug)]
pub enum Command {
    Play(Play),
    Ability(Ability),
}

impl Command {
    pub fn index(&self) -> i32 {
        match self {
            Command::Play(p) => p.index,
            Command::Ability(a) => a.index,
        }
    }

    pub fn side(&self) -> i32 {
        match self {
            Command::Play(p) => p.side,
            Command::Ability(a) => a.side,
        }
    }

    pub fn given_tick(&self) -> i32 {
        match self {
            Command::Play(p) => p.given_tick,
            Command::Ability(a) => a.given_tick,
        }
    }
}

/// How a replay's command was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gave {
    /// Through the player's commands, as recorded.
    Given,
    /// Not in hand, its option not the one known, or refused: queued as recorded.
    RefusedAtGiving,
    /// The placement search moves the point: queued as recorded.
    PointMoved,
    /// The giving is not modelled: queued as recorded.
    NotModelled,
}

/// The labeller's view of a run, called as each command is given. Every method defaults to nothing.
pub trait Hooks {
    fn decision_begins(&mut self, _run: &Run) {}
    /// Before the command is given, with the battle as it stands at its tick.
    fn command(&mut self, _run: &Run, _command: &Command) {}
    /// A play: its deck index, whether the variant option is the one the client knows, its search card.
    fn play(&mut self, _run: &mut Run, _play: &Play, _deck_index: i32, _option_known: bool, _searched: Option<&DeployCard>) {}
    /// An ability: the champion slot whose unit the command names, if any.
    fn ability(&mut self, _run: &mut Run, _ability: &Ability, _slot: Option<i32>) {}
    fn gave(&mut self, _run: &Run, _command: &Command, _gave: Gave) {}
}

impl Hooks for () {}

pub struct Run {
    pub plan: ScenarioPlan,
    pub end_tick: i32,
    pub env: LadderEnv,
    pub buffers: Buffers,
    by_tick: BTreeMap<i32, Vec<Command>>,
    pub command_count: usize,
    items_checked: usize,
    /// Per side, the (given, run) ticks of its commands queued as recorded.
    pub as_recorded: [Vec<[i32; 2]>; 2],
    pub decisions: i32,
}

/// Why a replay does not start: an unsupported input or an illegal argument.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartError {
    Unsupported(String),
    Argument(String),
}

impl StartError {
    pub fn message(&self) -> &str {
        match self {
            StartError::Unsupported(m) | StartError::Argument(m) => m,
        }
    }
}

/// `ReplayLabeller.start(replay, tick)`: the env running at `tick` of the replay, and its plan.
pub fn start(shared: &Arc<Shared>, replay: &Value, tick: i32) -> Result<Run, StartError> {
    let plan = ReplayScenario::new(&shared.tables, ScenarioShape::Replay)
        .translate(JNode::new(replay))
        .map_err(|e| match e {
            ScenarioError::Unsupported(u) => StartError::Unsupported(format!("unsupported: {} ({})", u.feature, u.input)),
            ScenarioError::Failure(f) => StartError::Argument(f.message().to_owned()),
        })?;
    let end_tick = replay.get("endTick").and_then(Value::as_i64).map_or(-1, |t| t as i32);
    let mut run = Run::new(shared.clone(), plan, end_tick);
    match fault::caught(|| run.start_at(tick, &mut ())) {
        Ok(Ok(())) => Ok(run),
        Ok(Err(e)) => Err(e),
        Err(payload) => match payload.downcast::<CoreFailure>() {
            Ok(core) => Err(StartError::Unsupported(format!(
                "the battle core failed before the start tick: {}: {}",
                core.error_class, core.message
            ))),
            Err(other) => Err(StartError::Argument(fault::panic_message(&*other))),
        },
    }
}

impl Run {
    pub fn new(shared: Arc<Shared>, plan: ScenarioPlan, end_tick: i32) -> Self {
        let mut all: Vec<Command> = plan.plays.iter().cloned().map(Command::Play).collect();
        all.extend(plan.abilities.iter().cloned().map(Command::Ability));
        all.sort_by_key(Command::index);
        let command_count = all.len();
        let mut by_tick: BTreeMap<i32, Vec<Command>> = BTreeMap::new();
        for command in all {
            by_tick.entry(command.given_tick()).or_default().push(command);
        }
        Run {
            env: LadderEnv::new(shared),
            buffers: Buffers::default(),
            plan,
            end_tick,
            by_tick,
            command_count,
            items_checked: 0,
            as_recorded: Default::default(),
            decisions: 0,
        }
    }

    pub fn reset(&mut self) {
        let plan = self.plan.clone();
        self.env.reset_replay(&mut self.buffers.out(), &plan);
    }

    pub fn tick(&self) -> i32 {
        self.env.tick()
    }

    pub fn at_end(&self) -> bool {
        self.end_tick >= 0 && self.tick() >= self.end_tick
    }

    /// Whether a command of the seat queued as recorded was given before `tick` and runs at or after it.
    pub fn unpromised(&self, seat: i32, tick: i32) -> bool {
        self.as_recorded[seat as usize].iter().any(|c| c[0] < tick && tick <= c[1])
    }

    /// The commands given at `from` or later.
    pub fn commands_from(&self, from: i32) -> usize {
        self.by_tick.range(from..).map(|(_, c)| c.len()).sum()
    }

    /// One decision: per tick the commands of that tick given, the battle advanced, items checked.
    pub fn drive_decision(&mut self, hooks: &mut impl Hooks) -> Result<(), ScenarioError> {
        hooks.decision_begins(self);
        self.env.begin_decision();
        let mut t = 0;
        while t < self.env.config().decision_ticks && !self.env.over() && !self.at_end() {
            let now = self.by_tick.get(&self.tick()).cloned().unwrap_or_default();
            for command in &now {
                hooks.command(self, command);
                let gave = match command {
                    Command::Play(play) => self.give_play(play, hooks),
                    Command::Ability(ability) => self.give_ability(ability, hooks),
                };
                hooks.gave(self, command, gave);
            }
            self.env.advance();
            self.items_checked = replay_battle::check_items(self.env.battle(), &self.plan, self.items_checked)
                .map_err(ScenarioError::Unsupported)?;
            t += 1;
        }
        self.env.end_decision(&mut self.buffers.out());
        Ok(())
    }

    /// The battle stepped on with no command given, as crsim-outcome runs it past the replay's end, until it is
    /// over (true) or reaches `limit` (false).
    pub fn step_past_end(&mut self, limit: i32) -> Result<bool, ScenarioError> {
        loop {
            if self.env.over() {
                return Ok(true);
            }
            if self.tick() >= limit {
                return Ok(false);
            }
            self.env.advance();
            self.items_checked = replay_battle::check_items(self.env.battle(), &self.plan, self.items_checked)
                .map_err(ScenarioError::Unsupported)?;
        }
    }

    /// `startAt(tick)`: the replay driven to its decision at `start_tick`.
    pub fn start_at(&mut self, start_tick: i32, hooks: &mut impl Hooks) -> Result<(), StartError> {
        let decision_ticks = self.env.config().decision_ticks;
        if start_tick < 0 || start_tick % decision_ticks != 0 {
            return Err(StartError::Argument(format!(
                "a start tick is a decision's, a multiple of {decision_ticks} from 0, got {start_tick}"
            )));
        }
        if self.end_tick >= 0 && start_tick >= self.end_tick {
            return Err(StartError::Argument(format!(
                "a start tick before the replay's end tick {}, got {start_tick}",
                self.end_tick
            )));
        }
        self.reset();
        while self.tick() < start_tick && !self.env.done() && !self.at_end() {
            self.drive_decision(hooks).map_err(|e| match e {
                ScenarioError::Unsupported(u) => {
                    StartError::Unsupported(format!("unsupported before the start tick: {} ({})", u.feature, u.input))
                }
                ScenarioError::Failure(f) => StartError::Argument(f.message().to_owned()),
            })?;
            self.decisions += 1;
        }
        if self.env.done() || self.tick() != start_tick {
            let state = if self.env.done() { "is over" } else { "stops" };
            return Err(StartError::Argument(format!(
                "the replay's battle {state} at tick {}, not running at the start tick {start_tick}",
                self.tick()
            )));
        }
        for seat in 0..2 {
            if self.unpromised(seat, start_tick) {
                return Err(StartError::Unsupported(format!(
                    "side {seat} has a command queued as the replay states it waiting to run at the start tick \
                     {start_tick}: its client's promise of it is not established, so its seat's view is not"
                )));
            }
        }
        Ok(())
    }
}
