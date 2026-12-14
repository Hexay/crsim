//! Where the children of a spawn stand: offsets, rings and mirrors.

use crate::pathfinding::math::fixed_math;

pub const NO_REACH: i32 = -1;

/// The quarter turns the in-front offset is tried at, in order.
pub const TURNS: [i32; 4] = [0, 90, 180, 270];

/// True when a child may stand at the point.
pub trait Passable {
    fn test(&self, x: i32, y: i32) -> bool;
}

impl<F: Fn(i32, i32) -> bool> Passable for F {
    fn test(&self, x: i32, y: i32) -> bool {
        self(x, y)
    }
}

pub fn position(
    x: i32,
    y: i32,
    index: i32,
    count: i32,
    no_offset: bool,
    radius: i32,
    passable: &impl Passable,
) -> Vec<i32> {
    position_reach(x, y, index, count, no_offset, radius, NO_REACH, 0, 0, passable)
}

#[allow(clippy::too_many_arguments)]
pub fn position_reach(
    x: i32,
    y: i32,
    index: i32,
    count: i32,
    no_offset: bool,
    radius: i32,
    reach: i32,
    team: i32,
    arena_width: i32,
    passable: &impl Passable,
) -> Vec<i32> {
    position_turn(x, y, index, count, no_offset, radius, 0, reach, team, arena_width, passable)
}

#[allow(clippy::too_many_arguments)]
pub fn position_turn(
    x: i32,
    y: i32,
    index: i32,
    count: i32,
    no_offset: bool,
    radius: i32,
    turn: i32,
    reach: i32,
    team: i32,
    arena_width: i32,
    passable: &impl Passable,
) -> Vec<i32> {
    if radius != 0 {
        return ring(x, y, index, count, count, turn, radius);
    }
    if !no_offset && reach == NO_REACH {
        std::panic::panic_any(crsim_tables::Refusal::new(
            "children with no radius stand in front of a source that is not a character by its \
             own offset, which is not established",
        ));
    }
    let half = arena_width >> 1;
    for degrees in TURNS {
        let mut offset = [0, if no_offset { 0 } else { reach }];
        fixed_math::rotate1024(&mut offset, degrees);
        // Mirrored right of the arena's middle, and toward the enemy for the top team.
        if x > half {
            offset[0] = -offset[0];
        }
        if team == 1 {
            offset[1] = -offset[1];
        }
        let px = offset[0] + x;
        let py = offset[1] + y;
        if passable.test(px, py) {
            return vec![px, py];
        }
    }
    vec![x + 1, y]
}

pub fn ring(
    x: i32,
    y: i32,
    index: i32,
    count: i32,
    total: i32,
    turn: i32,
    radius: i32,
) -> Vec<i32> {
    let angle = (count - 1 - index) * 360 / total + turn;
    let ox = toward_zero(fixed_math::sine1024(angle + 90) * radius);
    let oy = toward_zero(fixed_math::sine1024(angle) * radius);
    vec![ox + x, oy + y]
}

pub fn mirrored(at: &[i32], x: i32, y: i32, lane: i32, team: i32) -> Vec<i32> {
    let mut ox = at[0] - x;
    let mut oy = at[1] - y;
    if team != 0 {
        oy = -oy;
    }
    if lane == 1 {
        ox = -ox;
    }
    vec![ox + x, oy + y]
}

pub fn toward_zero(value: i32) -> i32 {
    (if value < 0 { value + 1023 } else { value }) >> 10
}
