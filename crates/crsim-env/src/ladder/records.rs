//! LadderEnv's nested records: commands given and not run, plays as the other side is shown them,
//! and the enemy elixir count that waits for a withheld play's card.

use crsim_core::pathfinding::grid_entities::EntityRef;

use crate::elixir_count::ElixirCount;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    pub name: String,
    pub side: i32,
    pub card: i32,
    pub x: i32,
    pub y: i32,
    pub run_tick: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbilityWaiting {
    pub name: String,
    pub side: i32,
    pub slot: i32,
    pub run_tick: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Given {
    pub side: i32,
    pub decision: i32,
}

/// A play placed on the field, as the other side's player is shown it. Held in the env's `seen`
/// arena; the lists share it by index.
#[derive(Clone, Debug)]
pub struct SeenPlay {
    pub side: i32,
    pub card_name: String,
    pub index: i32,
    pub cast_name: Option<String>,
    pub card: i32,
    pub cast: i32,
    pub form: i32,
    pub tick: i32,
    pub placed_x: i32,
    pub placed_y: i32,
    pub kind: i32,
    pub mirror: bool,
    pub cost: i32,
    pub production_stop_ms: i32,
    pub evolution_need: i32,
    pub diamond_tick: i32,
    pub tunnellers: Vec<EntityRef>,
    pub projectiles: Vec<EntityRef>,
    pub card_shown: bool,
    pub point_shown: bool,
    pub x: i32,
    pub y: i32,
    pub point_tick: i32,
    pub diamond_shown: bool,
}

impl SeenPlay {
    pub fn settled(&self) -> bool {
        self.card_shown && self.point_shown && (self.diamond_tick < 0 || self.diamond_shown)
    }
}

/// One tick of a side's elixir as the other side counts it.
#[derive(Clone, Debug)]
pub struct CountedTick {
    pub plays: Vec<usize>,
    pub spend: i32,
    pub gain: i32,
    pub full_bar_ms: i32,
}

impl CountedTick {
    fn withholds(&self, seen: &[SeenPlay]) -> bool {
        self.plays.iter().any(|&p| !seen[p].card_shown)
    }

    /// Counts the tick in the battle's order; whether a play's cost was left out.
    fn count(&self, seen: &[SeenPlay], count: &mut ElixirCount, max_elixir: i32) -> bool {
        let mut left = false;
        for &p in &self.plays {
            let play = &seen[p];
            if play.card_shown {
                count.play(play.cost, play.production_stop_ms);
            } else {
                left = true;
            }
        }
        count.spend(self.spend);
        count.gain(self.gain, max_elixir);
        count.regenerate(self.full_bar_ms, max_elixir);
        left
    }
}

/// A side's elixir as the other side counts it (see `crate::elixir_count`).
#[derive(Clone, Debug, Default)]
pub struct EnemyElixir {
    pub count: ElixirCount,
    before: Option<ElixirCount>,
    since: Vec<CountedTick>,
}

impl EnemyElixir {
    pub fn start(&mut self, elixir: i32) {
        self.count.start(elixir);
        self.before = None;
        self.since.clear();
    }

    pub fn count(&mut self, tick: CountedTick, seen: &[SeenPlay], max_elixir: i32) {
        if self.before.is_none() && !tick.withholds(seen) {
            tick.count(seen, &mut self.count, max_elixir);
            return;
        }
        let before = *self.before.get_or_insert(self.count);
        self.since.push(tick);
        let mut again = before;
        let mut left = false;
        for counted in &self.since {
            left |= counted.count(seen, &mut again, max_elixir);
        }
        self.count = again;
        if !left {
            self.before = None;
            self.since.clear();
        }
    }
}
