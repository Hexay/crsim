//! What the opponent model conditions on, read off the battle for one side in that side's own frame
//! (local y = 0 at its back line). One extractor feeds both the count tables (`key`) and scenario matching (`vec`).

use std::collections::HashMap;

use crate::game::{Game, TICKS_PER_SECOND};
use crate::perception;

pub const KEYS: usize = 5 * 4 * 4 * 3 * 2;
/// Own units then enemy units, lane × depth band (in elixir), then free elixir, double elixir, 4 princess towers.
pub const DIMS: usize = 16 + 1 + 1 + 4;
const DOUBLE_ELIXIR_TICK: i32 = 120 * TICKS_PER_SECOND;

/// Placements are learned in a canonical frame: x mirrored so the focus lane (the threat's, else our most
/// valuable unit's) is the left one. That pools left- and right-lane plays of the same idea.
#[derive(Clone, Debug)]
pub struct Situation {
    pub key: u16,
    pub vec: [f32; DIMS],
    /// The most advanced enemy unit on our half, side-local and canonical, and its unit name.
    pub threat: Option<(i32, i32)>,
    pub threat_unit: Option<String>,
    flip: bool,
    width: i32,
}

impl Situation {
    /// Maps x between the arena frame and the canonical one (an involution).
    pub fn canon_x(&self, x: i32) -> i32 {
        if self.flip { self.width - 1 - x } else { x }
    }

    pub fn of(game: &Game, side: i32, values: &HashMap<String, i64>) -> Self {
        let (width, height) = game.arena_size();
        let half = height / 2;
        let mut vec = [0f32; DIMS];
        let (mut threat_value, mut push_value) = (0i64, 0i64);
        let mut lanes = 0u16;
        let mut threat: Option<(i32, i32)> = None;
        let mut threat_unit = None;
        let mut own_best: Option<(i64, i32)> = None;
        for u in perception::units(game) {
            let y = game.mirror_y(side, u.y);
            let value = perception::value_of(values, &u);
            let lane = usize::from(u.x >= width / 2);
            let band = (y * 4 / height).clamp(0, 3) as usize;
            let own = u.side == side;
            vec[usize::from(!own) * 8 + lane * 4 + band] += value as f32 / 1000.0;
            if own && own_best.is_none_or(|(v, _)| value > v) {
                own_best = Some((value, u.x));
            }
            if own && y >= half {
                push_value += value;
            } else if !own && y < half {
                threat_value += value;
                lanes |= 1 << lane;
                if threat.is_none_or(|(_, ty)| y < ty) {
                    threat = Some((u.x, y));
                    threat_unit = Some(u.data.name.clone());
                }
            }
        }
        let elixir = game.free_elixir(side);
        let double = game.tick() >= DOUBLE_ELIXIR_TICK;
        vec[16] = elixir as f32;
        vec[17] = f32::from(u8::from(double));
        for t in game.towers().iter().filter(|t| !t.king) {
            let base = if t.side == side { 18 } else { 20 };
            vec[base + usize::from(t.x >= width / 2)] = t.hp as f32 / t.max_hp.max(1) as f32;
        }
        let key = key(elixir, threat_value, lanes, push_value, double);
        let focus = threat.map(|t| t.0).or(own_best.map(|b| b.1));
        let mut s = Situation { key, vec, threat, threat_unit, flip: focus.is_some_and(|x| x >= width / 2), width };
        s.threat = threat.map(|(x, y)| (s.canon_x(x), y));
        s
    }
}

fn key(elixir: i32, threat: i64, lanes: u16, push: i64, double: bool) -> u16 {
    let e = match elixir {
        ..=2 => 0,
        3..=4 => 1,
        5..=6 => 2,
        7..=8 => 3,
        _ => 4,
    };
    let t = match threat {
        0 => 0,
        1..2500 => 1,
        2500..6000 => 2,
        _ => 3,
    };
    let p = match push {
        0 => 0,
        1..3000 => 1,
        _ => 2,
    };
    (((e * 4 + t) * 4 + lanes) * 3 + p) * 2 + u16::from(double)
}
