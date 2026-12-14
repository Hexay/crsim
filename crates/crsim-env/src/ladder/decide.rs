//! One decision: both seats' actions given, the battle stepped `decision_ticks`, what ran read back.
//! `begin_decision`, `advance` and `end_decision` are the hooks a replay's run drives one at a time.


use crsim_core::battle::unit::ability_command;
use crsim_core::battle::unit::ability_data::AbilityData;
use crsim_core::battle::unit::standard1v1_battle::AbilityUse;
use crsim_core::battle::r#match::match_side::MatchSide;
use crsim_core::pathfinding::grid_entities::EntityRef;

use super::LadderEnv;
use super::records::CountedTick;
use crate::fault::{core, env_error};
use crate::out::Out;
use crate::schema;

impl LadderEnv {
    pub fn step(&mut self, out: &mut Out<'_>, action0: i32, action1: i32) {
        if self.done {
            env_error("the episode is over: reset the environment");
        }
        self.action_log.push(action0);
        self.action_log.push(action1);
        self.begin_decision();
        let first = self.first_side;
        self.apply(out, first, if first == 0 { action0 } else { action1 });
        self.apply(out, 1 - first, if first == 0 { action1 } else { action0 });
        let mut t = 0;
        while t < self.shared.config.decision_ticks && !self.over() {
            self.advance();
            t += 1;
        }
        self.end_decision(out);
    }

    pub fn begin_decision(&mut self) {
        self.first_side = self.episode_step % 2;
        self.last_refusal = [schema::REFUSAL_NONE; 2];
        self.illegal_now = [0; 2];
        self.last_run_refusal = [0; 2];
        self.last_ability_run_refusal = [0; 2];
        self.not_modelled = 0;
    }

    pub fn first_side(&self) -> i32 {
        self.first_side
    }

    pub fn advance(&mut self) {
        let standard = self.standard.as_mut().expect("a battle");
        core(|| standard.step());
        self.bars.watch(&standard.world);
        self.track_plays();
        self.count_elixir();
    }

    fn count_elixir(&mut self) {
        let mut spend = [0; 2];
        let standard = self.standard.as_ref().expect("a battle");
        let uses = &standard.book.ability_uses;
        while self.ability_uses_counted < uses.len() {
            let used = &uses[self.ability_uses_counted];
            if used.outcome.code == ability_command::OK {
                // The ability's cost, as its row publishes it: what the player sees used.
                if let Some(cost) = self.used_ability_cost(used).filter(|&c| c >= 1) {
                    spend[(used.side & 1) as usize] += cost * MatchSide::SCALE;
                }
            }
            self.ability_uses_counted += 1;
        }
        let ladder = self.ladder();
        // A step that ticked no entities regenerates nothing: its tick counts with no rate.
        let full_bar_ms = if ladder.is_last_ticked() { ladder.timeline.full_bar_ms } else { 0 };
        for side in 0..2 {
            let gain = self.battle_mut().world.events.take_shown_gain(side as i32);
            let tick = CountedTick {
                plays: std::mem::take(&mut self.plays_now[side]),
                spend: spend[side],
                gain,
                full_bar_ms,
            };
            self.elixir_counts[side].count(tick, &self.seen, self.max_elixir);
        }
    }

    fn used_ability_cost(&self, used: &AbilityUse) -> Option<i32> {
        let standard = self.battle();
        let w = &standard.world;
        let cost = |a: &Option<AbilityData>| a.as_ref().map(|a| a.mana_cost);
        for play in standard.book.plays.iter().filter(|p| p.side == used.side) {
            for &unit in &play.units {
                if w.we(unit).name() == used.unit {
                    return cost(&w.we(unit).data.ability);
                }
            }
        }
        used.outcome.requested.first().and_then(|&r| cost(&w.we(r).data.ability))
    }

    fn ability_casters(&self, used: &AbilityUse) -> Vec<EntityRef> {
        if !used.outcome.requested.is_empty() {
            return used.outcome.requested.clone();
        }
        let standard = self.battle();
        let w = &standard.world;
        for play in standard.book.plays.iter().filter(|p| p.side == used.side) {
            for &unit in &play.units {
                if w.we(unit).name() == used.unit {
                    return vec![unit];
                }
            }
        }
        Vec::new()
    }

    pub fn end_decision(&mut self, out: &mut Out<'_>) {
        self.read_plays();
        self.read_ability_uses();
        self.episode_step += 1;
        let over = self.over();
        let max_ticks = self.shared.config.max_ticks;
        self.truncated = !over && max_ticks > 0 && self.tick() >= max_ticks;
        self.done = self.truncated || over;
        self.observe(out);
    }

    fn read_ability_uses(&mut self) {
        let count = self.battle().book.ability_uses.len();
        while self.ability_uses_seen < count {
            let used = self.battle().book.ability_uses[self.ability_uses_seen].clone();
            if used.outcome.code == ability_command::OK {
                // Both players see the champion cast: its row shows when its ability last ran.
                for unit in self.ability_casters(&used) {
                    let id = self.battle().world.base_id(unit);
                    self.ability_ran.insert(id, used.tick);
                }
            }
            let before = self.ability_waiting.len();
            self.ability_waiting.retain(|w| w.name != used.name);
            if self.ability_waiting.len() != before && used.outcome.code != ability_command::OK {
                self.last_ability_run_refusal[used.side as usize] = used.outcome.code;
            }
            self.ability_uses_seen += 1;
        }
    }

    fn read_plays(&mut self) {
        let standard = self.standard.as_ref().expect("a battle");
        let plays = &standard.book.plays;
        while self.plays_seen < plays.len() {
            let play = &plays[self.plays_seen];
            self.plays_seen += 1;
            if !self.given_cards.contains_key(&play.name) {
                continue;
            }
            self.waiting.retain(|w| w.name != play.name);
            let side = play.side as usize;
            if play.match_code != 0 {
                self.last_run_refusal[side] = play.match_code;
                continue;
            }
            if !play.result.as_ref().is_some_and(|r| r.placed()) {
                self.last_run_refusal[side] = schema::RUN_NOT_PLACED;
            }
        }
    }

    pub(crate) fn refuse(&mut self, side: i32, code: i32) {
        self.last_refusal[side as usize] = code;
        self.illegal_now[side as usize] = 1;
        self.illegal_total[side as usize] += 1;
    }
}
