//! One match as the simulation steps it: the millisecond clock, the tick counter, the mode and the
//! command queue. The holder and the mode's state live in the host (`BattleHost`), which also runs
//! each command's body: a command is plain data `C` the host interprets.

use super::battle_command::BattleCommand;
use super::battle_mode::BattleMode;

pub const STEP_MS: i32 = 50;
pub const STEPS_PER_SECOND: i32 = 1000 / STEP_MS;

/// What `Battle.step` asks of the mode, the holder and the commands' bodies.
pub trait BattleHost<C> {
    /// `&mut`: the Ladder match caches its kings on the first look.
    fn is_over(&mut self, battle: &Battle<C>) -> bool;

    fn before_commands(&mut self, _battle: &mut Battle<C>) {}

    /// Runs the step in the battle's place when the mode's rules replace it.
    fn replaces_step(&mut self, _battle: &mut Battle<C>) -> bool {
        false
    }

    fn update(&mut self, battle: &mut Battle<C>) -> bool;

    fn after_tick(&mut self, _battle: &mut Battle<C>, _ticked: bool) {}

    fn execute(&mut self, battle: &mut Battle<C>, command: C);

    fn holder_tick(&mut self, tick: i32);

    fn holder_cleanup(&mut self);
}

#[derive(Clone, Debug)]
pub struct Battle<C> {
    mode: BattleMode,
    commands: Vec<BattleCommand<C>>,
    next_command: u64,
    tick: i32,
    clock_ms: i32,
}

impl<C> Battle<C> {
    pub fn new(mode: BattleMode) -> Self {
        Battle { mode, commands: Vec::new(), next_command: 0, tick: 0, clock_ms: 0 }
    }

    pub fn mode(&self) -> BattleMode {
        self.mode
    }

    pub fn tick(&self) -> i32 {
        self.tick
    }

    pub fn clock_ms(&self) -> i32 {
        self.clock_ms
    }

    pub fn set_mode(&mut self, mode: BattleMode) {
        if self.tick != 0 {
            panic!("the mode is set before the first step, not on tick {}", self.tick);
        }
        self.mode = mode;
    }

    /// Queues a command and returns its identity, which `unqueue` takes.
    pub fn queue(&mut self, tick: i32, action: C) -> u64 {
        if tick < self.tick {
            panic!("command is due on tick {tick} but the battle is on tick {}", self.tick);
        }
        let id = self.next_command;
        self.next_command += 1;
        self.commands.push(BattleCommand { id, tick, action });
        id
    }

    pub fn unqueue(&mut self, id: u64) -> bool {
        for i in 0..self.commands.len() {
            if self.commands[i].id == id {
                self.commands.remove(i);
                return true;
            }
        }
        false
    }

    pub fn queued(&self) -> &[BattleCommand<C>] {
        &self.commands
    }

    pub fn step(&mut self, host: &mut impl BattleHost<C>) {
        if host.is_over(self) {
            return;
        }
        self.clock_ms += STEP_MS;
        host.before_commands(self);
        if host.replaces_step(self) {
            self.tick += 1;
            return;
        }
        self.execute_due_commands(host);
        let ticked = self.run_update(host);
        host.after_tick(self, ticked);
        self.tick += 1;
    }

    pub fn run_commands(&mut self, host: &mut impl BattleHost<C>) {
        self.execute_due_commands(host);
    }

    pub fn run_update(&mut self, host: &mut impl BattleHost<C>) -> bool {
        let ticked = host.update(self);
        if ticked {
            host.holder_tick(self.tick);
        } else {
            host.holder_cleanup();
        }
        ticked
    }

    fn execute_due_commands(&mut self, host: &mut impl BattleHost<C>) {
        // Indexed, so a command queued by another during the pass is reached in the same pass.
        let mut i = 0;
        while i < self.commands.len() {
            if self.commands[i].tick <= self.tick {
                let command = self.commands.remove(i);
                host.execute(self, command.action);
            } else {
                i += 1;
            }
        }
    }
}
