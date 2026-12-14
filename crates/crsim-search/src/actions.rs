//! The schema-v4 env action space and the factorised joint action space the nets and the search share.
//! A Python learner mirroring it must stay identical.

/// Schema v4: wait, 4 hand slots x 576 tiles, 2 abilities.
pub const ENV_ACTIONS: usize = 2307;
pub const OBS_INTS: usize = 7024;
pub const COLS: i32 = 18;
pub const ROWS: i32 = 32;
pub const TILES: usize = (COLS * ROWS) as usize;
pub const HAND_SLOTS: usize = 4;
pub const ABILITY_SLOTS: usize = 2;
pub const FIRST_ABILITY: i32 = 1 + (HAND_SLOTS * TILES) as i32;
pub const TILE_UNITS: i32 = 1000;

/// wait(Δ) options, in decisions.
pub const WAIT_DECISIONS: [i32; 4] = [1, 2, 4, 8];
pub const WAITS: usize = WAIT_DECISIONS.len();
pub const FIRST_PLAY: usize = WAITS;
pub const FIRST_JOINT_ABILITY: usize = FIRST_PLAY + HAND_SLOTS * TILES;
/// Joint actions: waits, plays, abilities.
pub const JOINT: usize = FIRST_JOINT_ABILITY + ABILITY_SLOTS;

/// A joint action decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint {
    Wait { decisions: i32 },
    Play { slot: i32, tile: i32 },
    Ability { slot: i32 },
}

pub fn decode(j: usize) -> Joint {
    assert!(j < JOINT, "no joint action {j}");
    if j < FIRST_PLAY {
        Joint::Wait { decisions: WAIT_DECISIONS[j] }
    } else if j < FIRST_JOINT_ABILITY {
        let p = j - FIRST_PLAY;
        Joint::Play { slot: (p / TILES) as i32, tile: (p % TILES) as i32 }
    } else {
        Joint::Ability { slot: (j - FIRST_JOINT_ABILITY) as i32 }
    }
}

/// The env action a joint action gives at its first decision (a wait gives 0 for each of its decisions).
pub fn env_action(j: usize) -> i32 {
    match decode(j) {
        Joint::Wait { .. } => 0,
        Joint::Play { slot, tile } => 1 + slot * TILES as i32 + tile,
        Joint::Ability { slot } => FIRST_ABILITY + slot,
    }
}

/// The joint action of an env action; an env wait is wait(1).
pub fn joint_of_env(a: i32) -> usize {
    match a {
        0 => 0,
        a if a < FIRST_ABILITY => FIRST_PLAY + (a - 1) as usize,
        a => FIRST_JOINT_ABILITY + (a - FIRST_ABILITY) as usize,
    }
}

/// Joint legality from an env mask: every wait is legal, plays and abilities as the env opens them.
pub fn joint_mask(env_mask: &[u8], out: &mut [bool]) {
    assert_eq!(env_mask.len(), ENV_ACTIONS);
    assert_eq!(out.len(), JOINT);
    out[..WAITS].fill(true);
    for (o, &m) in out[FIRST_PLAY..].iter_mut().zip(&env_mask[1..]) {
        *o = m != 0;
    }
}

/// Env action of `slot` dropped at the centre of tile (col, row) of the seat's frame.
pub fn play(slot: i32, col: i32, row: i32) -> i32 {
    1 + slot * TILES as i32 + row * COLS + col
}

/// Seat-frame point (x', y') to world (an involution).
pub fn seat_to_world(seat: i32, x: i32, y: i32, width: i32, height: i32) -> (i32, i32) {
    if seat == 0 { (width - x, y) } else { (x, height - y) }
}

/// The tile of the seat's frame holding a world point, clamped onto the grid.
pub fn world_to_tile(seat: i32, x: i32, y: i32, width: i32, height: i32) -> (i32, i32) {
    let (sx, sy) = seat_to_world(seat, x, y, width, height);
    ((sx / TILE_UNITS).clamp(0, COLS - 1), (sy / TILE_UNITS).clamp(0, ROWS - 1))
}

/// A tile centre of the seat's frame in world units.
pub fn tile_centre_world(seat: i32, tile: i32, width: i32, height: i32) -> (i32, i32) {
    let (col, row) = (tile % COLS, tile / COLS);
    seat_to_world(seat, col * TILE_UNITS + TILE_UNITS / 2, row * TILE_UNITS + TILE_UNITS / 2, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joint_round_trips_env_actions() {
        for a in 0..ENV_ACTIONS as i32 {
            assert_eq!(env_action(joint_of_env(a)), a);
        }
        assert_eq!(JOINT, 2310);
        assert_eq!(env_action(3), 0);
        assert_eq!(decode(JOINT - 1), Joint::Ability { slot: 1 });
    }

    #[test]
    fn frames_round_trip() {
        for seat in 0..2 {
            for tile in [0, 17, 300, 575] {
                let (x, y) = tile_centre_world(seat, tile, 18000, 32000);
                let (c, r) = world_to_tile(seat, x, y, 18000, 32000);
                assert_eq!(r * COLS + c, tile);
            }
        }
    }
}
