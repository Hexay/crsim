//! Static evaluation of a battle state for one side, in milli-towers (1000 = one full princess tower).

use std::collections::HashMap;

use crate::game::Game;
use crate::perception::{self, Unit};

const KING_WEIGHT: i64 = 3;
/// A fallen princess tower is a crown: worth this on top of its hp.
const CROWN: i64 = 1500;
const WIN: i64 = 100_000;
/// Milli-towers per milli-elixir of material on the field and in the bank (Daybreak's 0.3 × material, scaled).
const MATERIAL_PER_MILLI_ELIXIR: (i64, i64) = (3, 100);
const ELIXIR_PER_ELIXIR: i64 = 20;

/// `waste` milli-towers per elixir leaked at the cap (charged to the side that leaked): the bank term alone is
/// capped at 10, so without it a line that sits on a full bar looks free.
pub fn score(game: &mut Game, side: i32, values: &HashMap<String, i64>, waste: i64) -> i64 {
    if game.decided() {
        let winner = game.winner();
        if winner >= 0 {
            return if winner == side { WIN } else { -WIN };
        }
    }
    let sign = |s: i32| if s == side { 1 } else { -1 };
    let mut total = 0;
    for t in game.towers() {
        let share = t.hp.max(0) as i64 * 1000 / t.max_hp.max(1) as i64;
        let weight = if t.king { KING_WEIGHT } else { 1 };
        let fallen = if t.hp <= 0 && !t.king { -CROWN } else { 0 };
        total += sign(t.side) * (share * weight + fallen);
    }
    for u in perception::units(game) {
        total += sign(u.side) * material(&u, values);
    }
    total += (game.free_elixir(side) - game.free_elixir(1 - side)) as i64 * ELIXIR_PER_ELIXIR;
    let leaked = (game.side(side).wasted - game.side(1 - side).wasted) as i64;
    total - leaked * waste / ELIXIR_UNIT
}

/// MatchSide elixir units per elixir.
const ELIXIR_UNIT: i64 = 10_000;

/// The default `waste` weight: a leaked elixir costs what a banked one is worth.
pub const WASTE_PER_ELIXIR: i64 = ELIXIR_PER_ELIXIR;

fn material(u: &Unit, values: &HashMap<String, i64>) -> i64 {
    let worth = perception::value_of(values, u) * u.hp as i64 / u.max_hp.max(1) as i64;
    worth * MATERIAL_PER_MILLI_ELIXIR.0 / MATERIAL_PER_MILLI_ELIXIR.1
}
