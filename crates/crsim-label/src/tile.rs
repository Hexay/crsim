//! The tile of a seat's frame a recorded point is labelled with, and the hand slot an observation shows a card in.

use crsim_core::battle::deploy::deploy_card::DeployCard;
use crsim_core::battle::unit::standard1v1_battle::Standard1v1Battle;
use crsim_env::schema::{COLS, H_HAND_CARD, HAND_SLOTS, ROWS, SEAT_INTS, TILE_UNITS, game_x, game_y, to_seat_x, to_seat_y};

/// A labelled tile: (col, row) of the seat's frame, and whether a tile centre's search sends to the point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    pub col: i32,
    pub row: i32,
    pub matched: bool,
}

fn sends(battle: &Standard1v1Battle, card: &DeployCard, side: i32, col: i32, row: i32, x: i32, y: i32) -> bool {
    battle
        .search_placement(card, side, game_x(side, col), game_y(side, row))
        .is_some_and(|sent| sent[0] == x && sent[1] == y)
}

/// `tile(battle, card, side, x, y, landing)`: under the landing rule the game-grid tile holding the point first,
/// then the touching tiles of the seat's frame (the holding one first); the holding tile, unmatched, else.
pub fn tile(battle: &Standard1v1Battle, card: Option<&DeployCard>, side: i32, x: i32, y: i32, landing: bool) -> Tile {
    let (game_col, game_row) = (x.div_euclid(TILE_UNITS), y.div_euclid(TILE_UNITS));
    if let Some(card) = card.filter(|_| landing && (0..COLS).contains(&game_col) && (0..ROWS).contains(&game_row)) {
        let col = to_seat_x(side, game_col * TILE_UNITS + TILE_UNITS / 2) / TILE_UNITS;
        let row = to_seat_y(side, game_row * TILE_UNITS + TILE_UNITS / 2) / TILE_UNITS;
        if sends(battle, card, side, col, row, x, y) {
            return Tile { col, row, matched: true };
        }
    }
    let cols = around(to_seat_x(side, x), COLS);
    let rows = around(to_seat_y(side, y), ROWS);
    if let Some(card) = card {
        for &row in &rows {
            for &col in &cols {
                if sends(battle, card, side, col, row, x, y) {
                    return Tile { col, row, matched: true };
                }
            }
        }
    }
    Tile { col: cols[0], row: rows[0], matched: false }
}

/// The tiles along an axis touching a coordinate: the one holding it (clamped), and the one before on a border.
fn around(at: i32, count: i32) -> Vec<i32> {
    let holding = at.div_euclid(TILE_UNITS).clamp(0, count - 1);
    let before = at.div_euclid(TILE_UNITS) - 1;
    if at.rem_euclid(TILE_UNITS) == 0 && (0..count).contains(&before) && before != holding {
        vec![holding, before]
    } else {
        vec![holding]
    }
}

/// The hand slot both seats' observation shows `card` (a vocabulary id) in for `seat`, if any.
pub fn slot_at(observation: &[i32], seat: i32, card: i32) -> Option<i32> {
    let at = seat as usize * SEAT_INTS + H_HAND_CARD;
    (0..HAND_SLOTS).find(|&k| observation[at + k as usize] == card)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn around_adds_the_tile_before_on_a_border_only() {
        assert_eq!(around(3500, COLS), vec![3]);
        assert_eq!(around(3000, COLS), vec![3, 2]);
        assert_eq!(around(0, COLS), vec![0]);
        assert_eq!(around(18000, COLS), vec![17]);
        assert_eq!(around(-1, ROWS), vec![0]);
    }
}
