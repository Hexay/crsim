//! A battle's walk through its timeline row: the section, the elixir rate and the play cooldown.

use super::battle_timeline::BattleTimeline;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Timeline {
    row: BattleTimeline,
    events: Vec<i32>,
    last_tick: i32,
    held_ticks: i32,
    pub time_ms: i32,
    pub first_advance: bool,
    pub frozen: bool,
    #[allow(dead_code)] // Set and never read.
    frozen_time_ms: i32,
    crowns_equal: bool,
    forced_rate_steps: i32,
    pub section: i32,
    section_elapsed_ms: i32,
    section_length_ms: i32,
    pub section_type: i32,
    pub rate: i32,
    rate_elapsed_ms: i32,
    rate_length_ms: i32,
    pub full_bar_ms: i32,
    cooldown: i32,
    cooldown_elapsed_ms: i32,
    cooldown_length_ms: i32,
    pub next_card_cooldown_ms: i32,
    events_passed: i32,
}

fn at(list: &[i32], index: i32) -> i32 {
    list[usize::try_from(index).expect("list index")]
}

impl Timeline {
    pub fn new(row: BattleTimeline) -> Self {
        let mut events: Vec<i32> = row.event_times.iter().map(|time| time * 1000).collect();
        for i in 0..events.len() {
            for j in i + 1..events.len() {
                if events[j] < events[i] {
                    events.swap(i, j);
                }
            }
        }
        let mut timeline = Timeline {
            row,
            events,
            last_tick: -1,
            held_ticks: 0,
            time_ms: 0,
            first_advance: false,
            frozen: false,
            frozen_time_ms: 0,
            crowns_equal: true,
            forced_rate_steps: 0,
            section: 0,
            section_elapsed_ms: 0,
            section_length_ms: 0,
            section_type: 0,
            rate: 0,
            rate_elapsed_ms: 0,
            rate_length_ms: 0,
            full_bar_ms: 0,
            cooldown: 0,
            cooldown_elapsed_ms: 0,
            cooldown_length_ms: 0,
            next_card_cooldown_ms: 0,
            events_passed: 0,
        };
        timeline.load(0, 0, 0);
        timeline
    }

    fn load(&mut self, section: i32, rate: i32, cooldown: i32) {
        self.section_length_ms = at(&self.row.section_lengths, section) * 1000;
        self.section_type = at(&self.row.section_types, section);
        self.rate_length_ms = at(&self.row.rate_lengths, rate) * 1000;
        self.full_bar_ms = at(&self.row.full_bar_ms, rate);
        self.cooldown_length_ms = at(&self.row.cooldown_lengths, cooldown) * 1000;
        self.next_card_cooldown_ms = at(&self.row.cooldown_ms, cooldown);
    }

    pub fn set_crowns_equal(&mut self, equal: bool) {
        self.crowns_equal = equal;
    }

    /// Moves the timeline to a tick; a second advance to the same tick does nothing.
    pub fn advance(&mut self, tick: i32) {
        self.first_advance = false;
        let tick = tick - self.held_ticks;
        if self.last_tick == tick {
            return;
        }
        if self.last_tick < 0 {
            self.first_advance = true;
        }
        let ms = tick * 50;
        let mut delta = ms - self.time_ms;
        self.last_tick = tick;
        self.time_ms = ms;
        if self.frozen {
            delta = 0;
        }
        self.advance_section(delta);
        self.advance_rate(delta);
        self.advance_cooldown(delta);
        while (self.events_passed as usize) < self.events.len()
            && at(&self.events, self.events_passed) <= ms
        {
            self.events_passed += 1;
        }
    }

    fn advance_section(&mut self, delta: i32) {
        self.section_elapsed_ms += delta;
        if self.section_elapsed_ms < self.section_length_ms || self.section_length_ms < 1 {
            return;
        }
        let mut current = self.section;
        let last = self.row.section_lengths.len() as i32 - 1;
        let limit = current.max(last);
        while current != limit {
            let next = at(&self.row.section_types, current + 1);
            if next == BattleTimeline::BONUS_TIME {
                break;
            }
            if next == BattleTimeline::OVERTIME && !self.crowns_equal {
                break;
            }
            self.section_elapsed_ms -= self.section_length_ms;
            self.section = current + 1;
            let length = at(&self.row.section_lengths, current + 1);
            self.load(current + 1, self.rate, self.cooldown);
            if self.section_elapsed_ms < self.section_length_ms || length <= 0 {
                break;
            }
            current += 1;
        }
    }

    fn advance_rate(&mut self, delta: i32) {
        self.rate_elapsed_ms += delta;
        if self.rate_elapsed_ms < self.rate_length_ms && self.forced_rate_steps < 1 {
            return;
        }
        let mut current = self.rate;
        loop {
            if self.rate_length_ms <= 0 && self.forced_rate_steps < 1 {
                break;
            }
            if current >= self.row.rate_lengths.len() as i32 - 1 {
                break;
            }
            self.rate_elapsed_ms -= self.rate_length_ms;
            if self.forced_rate_steps > 0 {
                self.rate_elapsed_ms = 0;
                self.forced_rate_steps -= 1;
            }
            current += 1;
            self.rate = current;
            self.load(self.section, current, self.cooldown);
            if self.rate_elapsed_ms < self.rate_length_ms && self.forced_rate_steps <= 0 {
                break;
            }
        }
    }

    fn advance_cooldown(&mut self, delta: i32) {
        self.cooldown_elapsed_ms += delta;
        if self.cooldown_elapsed_ms < self.cooldown_length_ms || self.cooldown_length_ms < 1 {
            return;
        }
        let mut current = self.cooldown;
        let last = self.row.cooldown_lengths.len() as i32 - 1;
        let limit = current.max(last);
        while current != limit {
            self.cooldown_elapsed_ms -= self.cooldown_length_ms;
            self.cooldown = current + 1;
            let length = at(&self.row.cooldown_lengths, current + 1);
            self.load(self.section, self.rate, current + 1);
            if self.cooldown_elapsed_ms < self.cooldown_length_ms || length <= 0 {
                break;
            }
            current += 1;
        }
    }

    /// The next step leaves the clock where it is (a best-of driver call's later STEPs).
    pub fn hold_step(&mut self) {
        self.held_ticks += 1;
    }

    /// Stops the counters: later advances move the time only.
    pub fn freeze(&mut self) {
        if self.frozen {
            return;
        }
        self.frozen = true;
        self.frozen_time_ms = self.time_ms;
    }

    pub fn section_left_ms(&self) -> i32 {
        (self.section_length_ms - self.section_elapsed_ms).max(0)
    }

    pub fn overtime(&self) -> bool {
        self.section_type == BattleTimeline::OVERTIME
    }

    /// Whether the section has run out with no section to move on to.
    pub fn time_up(&self) -> bool {
        if self.section_length_ms < 1 || self.section_elapsed_ms < self.section_length_ms {
            return false;
        }
        if self.section >= self.row.section_lengths.len() as i32 - 1 {
            return true;
        }
        let next = at(&self.row.section_types, self.section + 1);
        next == BattleTimeline::BONUS_TIME || next == BattleTimeline::OVERTIME && !self.crowns_equal
    }

    pub fn row(&self) -> &BattleTimeline {
        &self.row
    }
}
