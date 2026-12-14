//! The header's champion ability rows and the enemy's plays as the seat was shown them.

use crsim_core::battle::unit::tower_entity;

use crate::ladder::LadderEnv;
use crate::schema::*;

impl LadderEnv {
    pub(super) fn enemy_rows(&self, o: &mut [i32], seat: i32, tick: i32) {
        let enemy = (1 - seat) as usize;
        o[H_ENEMY_PLAY_COUNT] = self.placed_count[enemy];
        o[H_ENEMY_ELIXIR] = self.elixir_counts[enemy].count.elixir();
        let placed = &self.plays_placed[enemy];
        for r in 0..len::ENEMY_PLAY_ROWS {
            let at = H_ENEMY_PLAYS + r * len::ENEMY_PLAY_INTS;
            if r >= placed.len() {
                o[at] = -1;
                o[at + 1] = -1;
                continue;
            }
            let play = &self.seen[placed[placed.len() - 1 - r]];
            let mut flags = 0;
            flags |= if play.card_shown { PLAY_CARD_SHOWN } else { 0 };
            flags |= if play.point_shown { PLAY_POINT_SHOWN } else { 0 };
            flags |= if play.mirror && play.card_shown { PLAY_MIRROR } else { 0 };
            flags |= if play.diamond_shown { PLAY_EVOLUTION_DIAMOND } else { 0 };
            o[at] = if play.card_shown { play.card } else { UNKNOWN };
            o[at + 1] = if play.card_shown { play.cast } else { UNKNOWN };
            o[at + 2] = if play.card_shown { play.form } else { UNKNOWN };
            o[at + 3] = tick - play.tick;
            o[at + 4] = if play.point_shown { to_seat_x(seat, play.x) } else { UNKNOWN };
            o[at + 5] = if play.point_shown { to_seat_y(seat, play.y) } else { UNKNOWN };
            o[at + 6] = play.kind;
            o[at + 7] = flags;
            o[at + 8] = if play.point_shown { tick - play.point_tick } else { UNKNOWN };
        }
        let cards = &self.enemy_seen[seat as usize];
        let progress = &self.evolution_seen[enemy];
        for k in 0..DECK_SIZE as usize {
            let marked = cards.get(k).and_then(|c| progress.get(c));
            o[H_ENEMY_SEEN_EVOLUTION + k] = marked.map_or(UNKNOWN, |m| m[0]);
            o[H_ENEMY_SEEN_EVOLUTION_NEED + k] = marked.map_or(0, |m| m[1]);
        }
    }

    pub(super) fn ability_rows(&mut self, o: &mut [i32], seat: i32, tick: i32) {
        for k in 0..len::ABILITY_SLOTS {
            let at = H_ABILITY + k * len::ABILITY_INTS;
            let unit = self.find_ability_unit(seat, k as i32);
            let standard = self.standard.as_mut().expect("a battle");
            let king = standard.world.king_tower(seat).expect("a king tower");
            let w = &standard.world;
            let slot = tower_entity::champion_slot(w, king, k as i32 + 1);
            let champion = slot.and_then(|s| s.champion.as_ref());
            o[at] = champion.map_or(-1, |c| self.shared.vocabulary.id(&c.name));
            let (state, cooldown, charges) = slot.map_or((0, 0, 0), |s| (s.state, s.cooldown_ms, s.charges));
            let shown = unit.filter(|&u| w.we(u).view.alive).map(|u| w.base_id(u));
            o[at + 1] = shown.map_or(-1, |id| self.seat_ids.of(seat, id));
            o[at + 2] = state;
            o[at + 3] = cooldown;
            o[at + 4] = charges;
            let mut ticks = 0;
            for w in self.ability_waiting.iter().filter(|w| w.side == seat && w.slot == k as i32) {
                ticks = ticks.max((w.run_tick - tick).max(0));
            }
            o[at + 5] = ticks;
        }
    }
}
