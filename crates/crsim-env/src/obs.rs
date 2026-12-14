//! The observation: per seat its header and entity rows, its mask and reward; then the info.
//! Layout and meaning: crate::schema.

mod entities;
mod rows;

use crsim_core::battle::r#match::hand::Hand;
use crsim_core::battle::r#match::ladder_match::LadderMatch;
use crsim_core::battle::r#match::match_side::MatchSide;

use crate::ladder::LadderEnv;
use crate::out::Out;
use crate::schema::*;

impl LadderEnv {
    pub(crate) fn observe(&mut self, out: &mut Out<'_>) {
        self.observation += 1;
        for seat in 0..2 {
            let o = out.seat(seat);
            o.fill(0);
            self.header(o, seat);
            self.entities(o, seat);
            self.mask(out.mask(seat), seat);
            out.rewards[seat as usize] = self.reward(seat);
        }
        let over = self.over();
        let winner = self.ladder().winner();
        let tick = self.tick();
        let world = &mut self.battle_mut().world;
        let crowns = [LadderMatch::crowns(world, 0), LadderMatch::crowns(world, 1)];
        let info = &mut *out.info;
        info[I_TICK] = tick;
        info[I_EPISODE_STEP] = self.episode_step;
        info[I_WINNER] = if !over {
            WINNER_NONE
        } else if winner == 0 || winner == 1 {
            winner
        } else {
            WINNER_DRAW
        };
        info[I_CROWNS_0] = crowns[0];
        info[I_CROWNS_1] = crowns[1];
        info[I_FAULT] = FAULT_NONE;
        info[I_RESET] = 0;
        info[I_ILLEGAL_0] = self.illegal_now[0];
        info[I_ILLEGAL_1] = self.illegal_now[1];
        info[I_TRUNCATED] = i32::from(self.truncated);
        info[I_FIRST_SIDE] = self.first_side;
        info[I_NOT_MODELLED] = self.not_modelled;
    }

    fn reward(&mut self, seat: i32) -> f32 {
        match self.result(seat) {
            WON => 1.0,
            LOST => -1.0,
            _ => 0.0,
        }
    }

    fn result(&mut self, seat: i32) -> i32 {
        if !self.over() {
            return RUNNING;
        }
        let winner = self.ladder().winner();
        if winner == seat {
            WON
        } else if winner == 1 - seat {
            LOST
        } else {
            DRAW
        }
    }

    fn header(&mut self, o: &mut [i32], seat: i32) {
        let tick = self.tick();
        o[H_TICK] = tick;
        o[H_RESULT] = self.result(seat);
        let world = &mut self.battle_mut().world;
        o[H_CROWNS] = LadderMatch::crowns(world, seat);
        o[H_CROWNS_ENEMY] = LadderMatch::crowns(world, 1 - seat);
        let standard = self.battle();
        o[H_ELIXIR_RESERVED] = self.commands.promised(standard, seat) * MatchSide::SCALE;
        let ladder = self.ladder();
        let own = ladder.side(seat);
        let vocabulary = &self.shared.vocabulary;
        let hand = &own.hand;
        let slots = hand.slots();
        let deck = own.deck();
        o[H_ELIXIR] = own.elixir;
        o[H_HAND_REFILL_MS] = hand.cooldown_ms;
        for (k, &index) in slots.iter().enumerate().take(len::HAND_SLOTS) {
            if index == Hand::EMPTY {
                o[H_HAND_CARD + k] = -1;
                continue;
            }
            let card = &deck[index as usize];
            o[H_HAND_CARD + k] = vocabulary.id(&card.name);
            o[H_HAND_COST + k] = card.cost;
            o[H_HAND_PENDING + k] = i32::from(self.commands.is_pending(standard, seat, index));
        }
        let queue = hand.queue();
        o[H_NEXT_CARD] = queue.first().map_or(-1, |&q| vocabulary.id(&deck[q as usize].name));
        for k in 0..len::QUEUE_SLOTS {
            o[H_QUEUE + k] = queue.get(k).map_or(-1, |&q| vocabulary.id(&deck[q as usize].name));
        }
        let seen = &self.enemy_seen[seat as usize];
        for k in 0..DECK_SIZE as usize {
            o[H_DECK + k] = deck.get(k).filter(|c| !c.is_empty_slot()).map_or(-1, |c| vocabulary.id(&c.name));
            o[H_ENEMY_SEEN + k] = seen.get(k).map_or(-1, |c| vocabulary.id(c));
        }
        let w = &standard.world;
        for (t, &tower) in self.towers[seat as usize].iter().enumerate() {
            let world = w.we(tower);
            let points = world.hit_points.as_ref().expect("a tower's hit points");
            o[H_TOWERS + 2 * t] = if world.view.alive { points.hit_points } else { 0 };
            o[H_TOWERS + 2 * t + 1] = points.maximum;
        }
        o[H_DECISION_TICKS] = self.shared.config.decision_ticks;
        o[H_PLAY_DELAY_TICKS] = PLAY_DELAY_TICKS;
        o[H_SEAT] = seat;
        o[H_EPISODE_STEP] = self.episode_step;
        let timeline = &ladder.timeline;
        o[H_TIME_MS] = timeline.time_ms;
        o[H_SECTION] = timeline.section;
        o[H_SECTION_TYPE] = timeline.section_type;
        o[H_SECTION_LEFT_MS] = timeline.section_left_ms();
        o[H_FULL_BAR_MS] = timeline.full_bar_ms;
        o[H_OVERTIME] = i32::from(timeline.overtime());
        o[H_PLAY_OPEN_IN_TICKS] = (ladder.start_cooldown_ticks - tick).max(0);
        o[H_LAST_REFUSAL] = self.last_refusal[seat as usize];
        o[H_LAST_RUN_REFUSAL] = self.last_run_refusal[seat as usize];
        o[H_ILLEGAL] = self.illegal_total[seat as usize];
        let mut rows = 0;
        for w in self.waiting.iter().filter(|w| w.side == seat) {
            if rows == len::PENDING_ROWS {
                break;
            }
            let at = H_PENDING + rows * len::PENDING_INTS;
            o[at] = w.card;
            o[at + 1] = to_seat_x(seat, w.x);
            o[at + 2] = to_seat_y(seat, w.y);
            o[at + 3] = (w.run_tick - tick).max(0);
            rows += 1;
        }
        o[H_PENDING_COUNT] = rows as i32;
        for r in rows..len::PENDING_ROWS {
            o[H_PENDING + r * len::PENDING_INTS] = -1;
        }
        for k in 0..(DECK_SIZE as usize).min(deck.len()) {
            o[H_DECK_SLOTS + k] = own.slot_flags(k as i32);
            let unknown = own.evolution_count_unknown(k as i32);
            o[H_DECK_EVOLUTION + k] = if unknown { -1 } else { own.evolution_count(k as i32) };
        }
        for (k, &index) in slots.iter().enumerate().take(len::HAND_SLOTS) {
            o[H_HAND_FORM + k] = if index == Hand::EMPTY { 0 } else { own.item(index).field };
        }
        let deck_len = deck.len();
        self.ability_rows(o, seat, tick);
        o[H_LAST_ABILITY_RUN_REFUSAL] = self.last_ability_run_refusal[seat as usize];
        for k in 0..(DECK_SIZE as usize).min(deck_len) {
            o[H_DECK_LEVEL + k] = self.level(seat, k as i32);
        }
        self.enemy_rows(o, seat, tick);
    }
}
