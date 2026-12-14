//! A minimal schema-v4-shaped observation of a `Game`, for tests and benches only: the header's tick, seat,
//! elixir, hand, towers and entity count, and entity rows (id, kind, side, x, y, hp, max_hp). Hand cards are
//! deck indices, not vocabulary ids, and `row` is -1: a net trained on crsim-env's real observation must
//! never be fed these.

use crsim_bot::game::Game;
use crsim_bot::perception;

use crate::actions::{OBS_INTS, seat_to_world};

const TICK: usize = 0;
const ELIXIR: usize = 2;
const HAND_CARD: usize = 7;
const HAND_COST: usize = 11;
const HAND_PENDING: usize = 15;
/// own king, left, right, then the enemy's: hp and max_hp each.
const TOWERS: usize = 36;
const ENTITY_COUNT: usize = 48;
const DECISION_TICKS: usize = 50;
const SEAT: usize = 52;
const HEADER_INTS: usize = 224;
const ENTITY_INTS: usize = 34;
const MAX_ENTITIES: usize = 200;
const KIND_CHARACTER: i32 = 1;
const KIND_TOWER: i32 = 2;

pub fn write(game: &Game, seat: i32, decision_ticks: i32, out: &mut [i32]) {
    assert_eq!(out.len(), OBS_INTS);
    out.fill(0);
    let (w, h) = game.arena_size();
    out[TICK] = game.tick();
    out[SEAT] = seat;
    out[DECISION_TICKS] = decision_ticks;
    out[ELIXIR] = game.free_elixir(seat) * 10_000;
    let hand = game.hand(seat);
    for (k, &index) in hand.iter().enumerate() {
        out[HAND_CARD + k] = index;
        out[HAND_COST + k] = if index >= 0 { game.card(seat, index).cost } else { 0 };
        out[HAND_PENDING + k] = i32::from(index >= 0 && game.playable(seat, k as i32).is_none());
    }
    let mut rows = Vec::new();
    for t in game.towers() {
        let (x, y) = seat_to_world(seat, t.x, t.y, w, h);
        let group = if t.side == seat { 0 } else { 3 };
        let place = if t.king { 0 } else if x < w / 2 { 1 } else { 2 };
        out[TOWERS + 2 * (group + place)] = t.hp.max(0);
        out[TOWERS + 2 * (group + place) + 1] = t.max_hp;
        rows.push((KIND_TOWER, i32::from(t.side != seat), x, y, t.hp.max(0), t.max_hp));
    }
    for u in perception::units(game) {
        let (x, y) = seat_to_world(seat, u.x, u.y, w, h);
        rows.push((KIND_CHARACTER, i32::from(u.side != seat), x, y, u.hp, u.max_hp));
    }
    rows.truncate(MAX_ENTITIES);
    out[ENTITY_COUNT] = rows.len() as i32;
    for (i, (kind, side, x, y, hp, max_hp)) in rows.into_iter().enumerate() {
        let r = &mut out[HEADER_INTS + i * ENTITY_INTS..HEADER_INTS + (i + 1) * ENTITY_INTS];
        r[..8].copy_from_slice(&[i as i32, kind, side, -1, x, y, hp, max_hp]);
    }
}
