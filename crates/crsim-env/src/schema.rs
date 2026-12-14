//! The flat layout of schema version 4: header, entity rows, mask, action codec, seat frames and codes.
//! Field names, state names and scales (what the metadata exports) are in `schema/names.rs`.

pub mod names;

use crsim_core::battle::r#match::evolution_item::EvolutionItem;
use crsim_core::battle::r#match::match_side::MatchSide;
use crsim_core::battle::unit::buff_instance;
use crsim_core::battle::unit::player_commands::Refusal;
use crsim_core::battle::unit::standard1v1_battle;

pub const VERSION: i32 = 4;
pub const MASK_ALL_TILES: i32 = 1;
pub const MASK_LANDING_TILES: i32 = 2;
pub const MASK_VERSION: i32 = MASK_LANDING_TILES;
pub const ID_BATTLE: i32 = 1;
pub const ID_SEAT_FIRST_SIGHT: i32 = 2;
pub const ID_VERSION: i32 = ID_SEAT_FIRST_SIGHT;

// TileMap.standard1v1(): 36 x 64 cells of 500 units; a tile is two cells (held by a test).
pub const TILE_UNITS: i32 = 1000;
pub const COLS: i32 = 18;
pub const ROWS: i32 = 32;
pub const TILES: i32 = COLS * ROWS;
pub const WIDTH_UNITS: i32 = 18000;
pub const HEIGHT_UNITS: i32 = 32000;
pub const HAND_SLOTS: i32 = 4;
pub const DECK_SIZE: i32 = 8;
pub const WAIT: i32 = 0;
pub const ABILITY_SLOTS: i32 = 2;
pub const FIRST_ABILITY: i32 = 1 + HAND_SLOTS * TILES;
pub const ACTIONS: i32 = FIRST_ABILITY + ABILITY_SLOTS;
pub const PLAY_DELAY_TICKS: i32 = standard1v1_battle::PLAY_DELAY_TICKS;
pub const PENDING_ROWS: i32 = HAND_SLOTS;
pub const PENDING_INTS: i32 = 4;
pub const ENEMY_PLAY_ROWS: i32 = 8;
pub const ENEMY_PLAY_INTS: i32 = 9;
pub const QUEUE_SLOTS: i32 = 4;

pub const H_TICK: usize = 0;
pub const H_RESULT: usize = 1;
pub const H_ELIXIR: usize = 2;
pub const H_ELIXIR_RESERVED: usize = 3;
pub const H_CROWNS: usize = 4;
pub const H_CROWNS_ENEMY: usize = 5;
pub const H_HAND_REFILL_MS: usize = 6;
pub const H_HAND_CARD: usize = 7;
pub const H_HAND_COST: usize = 11;
pub const H_HAND_PENDING: usize = 15;
pub const H_NEXT_CARD: usize = 19;
pub const H_DECK: usize = 20;
pub const H_ENEMY_SEEN: usize = 28;
pub const H_TOWERS: usize = 36;
pub const H_ENTITY_COUNT: usize = 48;
pub const H_ENTITY_OVERFLOW: usize = 49;
pub const H_DECISION_TICKS: usize = 50;
pub const H_PLAY_DELAY_TICKS: usize = 51;
pub const H_SEAT: usize = 52;
pub const H_PENDING_COUNT: usize = 53;
pub const H_EPISODE_STEP: usize = 54;
pub const H_TIME_MS: usize = 55;
pub const H_SECTION: usize = 56;
pub const H_SECTION_TYPE: usize = 57;
pub const H_SECTION_LEFT_MS: usize = 58;
pub const H_FULL_BAR_MS: usize = 59;
pub const H_OVERTIME: usize = 60;
pub const H_PLAY_OPEN_IN_TICKS: usize = 61;
pub const H_LAST_REFUSAL: usize = 62;
pub const H_LAST_RUN_REFUSAL: usize = 63;
pub const H_ILLEGAL: usize = 64;
pub const H_PENDING: usize = 65;
pub const H_DECK_SLOTS: usize = H_PENDING + (PENDING_ROWS * PENDING_INTS) as usize;
pub const H_DECK_EVOLUTION: usize = H_DECK_SLOTS + DECK_SIZE as usize;
pub const H_HAND_FORM: usize = H_DECK_EVOLUTION + DECK_SIZE as usize;
pub const H_ABILITY: usize = H_HAND_FORM + HAND_SLOTS as usize;
pub const ABILITY_INTS: i32 = 6;
pub const H_LAST_ABILITY_RUN_REFUSAL: usize = H_ABILITY + (ABILITY_SLOTS * ABILITY_INTS) as usize;
pub const H_ENEMY_PLAY_COUNT: usize = H_LAST_ABILITY_RUN_REFUSAL + 1;
pub const H_ENEMY_ELIXIR: usize = H_ENEMY_PLAY_COUNT + 1;
pub const H_ENEMY_PLAYS: usize = H_ENEMY_ELIXIR + 1;
pub const H_QUEUE: usize = H_ENEMY_PLAYS + (ENEMY_PLAY_ROWS * ENEMY_PLAY_INTS) as usize;
pub const H_DECK_LEVEL: usize = H_QUEUE + QUEUE_SLOTS as usize;
pub const H_ENEMY_SEEN_EVOLUTION: usize = H_DECK_LEVEL + DECK_SIZE as usize;
pub const H_ENEMY_SEEN_EVOLUTION_NEED: usize = H_ENEMY_SEEN_EVOLUTION + DECK_SIZE as usize;
pub const HEADER_INTS: usize = 224;

pub const SLOT_EVOLUTION: i32 = MatchSide::EVOLUTION_SLOT;
pub const SLOT_HERO: i32 = MatchSide::HERO_SLOT;
pub const FORM_EVOLVED: i32 = EvolutionItem::EVOLVED;
pub const FORM_HERO: i32 = EvolutionItem::HERO;

pub const PLAY_TROOP: i32 = 1;
pub const PLAY_AREA: i32 = 2;
pub const PLAY_LAUNCHED: i32 = 3;
pub const PLAY_THROWN: i32 = 4;
pub const PLAY_TUNNEL: i32 = 5;
pub const PLAY_CARD_SHOWN: i32 = 1;
pub const PLAY_POINT_SHOWN: i32 = 1 << 1;
pub const PLAY_MIRROR: i32 = 1 << 2;
pub const PLAY_EVOLUTION_DIAMOND: i32 = 1 << 3;

pub const UNKNOWN: i32 = -1;
pub const RUNNING: i32 = 0;
pub const WON: i32 = 1;
pub const LOST: i32 = 2;
pub const DRAW: i32 = 3;
pub const REFUSAL_NONE: i32 = 0;
pub const REFUSAL_MASKED: i32 = 100;
pub const REFUSAL_NOT_MODELLED: i32 = 101;
pub const RUN_NOT_PLACED: i32 = 1000;

pub const E_ID: usize = 0;
pub const E_KIND: usize = 1;
pub const E_SIDE: usize = 2;
pub const E_ROW: usize = 3;
pub const E_X: usize = 4;
pub const E_Y: usize = 5;
pub const E_HP: usize = 6;
pub const E_MAX_HP: usize = 7;
pub const E_SHIELD: usize = 8;
pub const E_STATE: usize = 9;
pub const E_FLAGS: usize = 10;
pub const E_LEVEL: usize = 11;
pub const E_DX: usize = 12;
pub const E_DY: usize = 13;
pub const E_TARGET: usize = 14;
pub const E_TARGET_X: usize = 15;
pub const E_TARGET_Y: usize = 16;
pub const E_DEPLOY_MS: usize = 17;
pub const E_ATTACK_MS: usize = 18;
pub const E_LOAD_MS: usize = 19;
pub const E_SPEED_PERCENT: usize = 20;
pub const E_HIT_SPEED_PERCENT: usize = 21;
pub const E_BUFF_COUNT: usize = 22;
pub const E_BUFFS: usize = 23;
pub const BUFF_SLOTS: usize = 3;
pub const E_AIM_X: usize = E_BUFFS + 2 * BUFF_SLOTS;
pub const E_AIM_Y: usize = E_AIM_X + 1;
pub const E_TIME_LEFT_MS: usize = E_AIM_Y + 1;
pub const E_RADIUS: usize = E_TIME_LEFT_MS + 1;
pub const E_ABILITY_TICKS: usize = E_RADIUS + 1;
pub const ENTITY_INTS: usize = E_ABILITY_TICKS + 1;
pub const NO_STATE: i32 = -1;
pub const NO_TARGET: i32 = -1;
pub const BUFF_FOREVER: i32 = buff_instance::FOREVER;
pub const MAX_ENTITIES: usize = 200;
pub const SEAT_INTS: usize = HEADER_INTS + MAX_ENTITIES * ENTITY_INTS;

pub const KIND_CHARACTER: i32 = 1;
pub const KIND_TOWER: i32 = 2;
pub const KIND_PROJECTILE: i32 = 3;
pub const KIND_AREA: i32 = 4;

pub const F_ALIVE: i32 = 1;
pub const F_HIDDEN: i32 = 1 << 1;
pub const F_INVISIBLE: i32 = 1 << 2;
pub const F_UNDERGROUND: i32 = 1 << 3;
pub const F_AIR: i32 = 1 << 4;
pub const F_BUILDING: i32 = 1 << 5;
pub const F_KING: i32 = 1 << 6;
pub const F_CLONE: i32 = 1 << 7;
pub const F_AWAKE: i32 = 1 << 8;
pub const F_NO_MOVE: i32 = 1 << 9;
pub const F_NO_ATTACK: i32 = 1 << 10;
pub const F_CHARGED: i32 = 1 << 11;

pub const I_TICK: usize = 0;
pub const I_EPISODE_STEP: usize = 1;
pub const I_WINNER: usize = 2;
pub const I_CROWNS_0: usize = 3;
pub const I_CROWNS_1: usize = 4;
pub const I_FAULT: usize = 5;
pub const I_RESET: usize = 6;
pub const I_ILLEGAL_0: usize = 7;
pub const I_ILLEGAL_1: usize = 8;
pub const I_TRUNCATED: usize = 9;
pub const I_FIRST_SIDE: usize = 10;
pub const I_NOT_MODELLED: usize = 11;
pub const INFO_INTS: usize = 12;
pub const WINNER_NONE: i32 = -1;
pub const WINNER_DRAW: i32 = 2;

pub const FAULT_NONE: i32 = 0;
pub const FAULT_REFUSAL: i32 = 1;
pub const FAULT_BUG: i32 = 2;
pub const FAULT_ENV_BUG: i32 = 3;

/// The action of a play of hand slot `slot` at tile (`col`, `row`) of the seat's frame.
pub fn play(slot: i32, col: i32, row: i32) -> i32 {
    assert!(
        (0..HAND_SLOTS).contains(&slot) && (0..COLS).contains(&col) && (0..ROWS).contains(&row),
        "no action for slot {slot} at tile {col}, {row}"
    );
    1 + slot * TILES + row * COLS + col
}

pub fn slot(action: i32) -> i32 {
    check_play(action);
    (action - 1) / TILES
}

pub fn col(action: i32) -> i32 {
    check_play(action);
    (action - 1) % TILES % COLS
}

pub fn row(action: i32) -> i32 {
    check_play(action);
    (action - 1) % TILES / COLS
}

fn check_play(action: i32) {
    assert!(action > WAIT && action < FIRST_ABILITY, "no play action {action}");
}

pub fn ability(slot: i32) -> i32 {
    assert!((0..ABILITY_SLOTS).contains(&slot), "no ability action for champion slot {slot}");
    FIRST_ABILITY + slot
}

pub fn is_ability(action: i32) -> bool {
    (FIRST_ABILITY..ACTIONS).contains(&action)
}

pub fn ability_slot(action: i32) -> i32 {
    assert!(is_ability(action), "no ability action {action}");
    action - FIRST_ABILITY
}

/// The game unit across of the centre of a tile of a seat's frame.
pub fn game_x(side: i32, col: i32) -> i32 {
    to_seat_x(side, col * TILE_UNITS + TILE_UNITS / 2)
}

pub fn game_y(side: i32, row: i32) -> i32 {
    to_seat_y(side, row * TILE_UNITS + TILE_UNITS / 2)
}

/// Mirrored across for side 0, kept for side 1; its own inverse.
pub fn to_seat_x(side: i32, x: i32) -> i32 {
    if side == 0 { WIDTH_UNITS - x } else { x }
}

/// Kept along for side 0, mirrored for side 1; its own inverse.
pub fn to_seat_y(side: i32, y: i32) -> i32 {
    if side == 0 { y } else { HEIGHT_UNITS - y }
}

pub fn refusal_code(refusal: Refusal) -> i32 {
    refusal as i32
}

/// The counts as lengths, for indexing and array types.
pub mod len {
    pub const ACTIONS: usize = super::ACTIONS as usize;
    pub const TILES: usize = super::TILES as usize;
    pub const COLS: usize = super::COLS as usize;
    pub const ROWS: usize = super::ROWS as usize;
    pub const HAND_SLOTS: usize = super::HAND_SLOTS as usize;
    pub const ABILITY_SLOTS: usize = super::ABILITY_SLOTS as usize;
    pub const ABILITY_INTS: usize = super::ABILITY_INTS as usize;
    pub const PENDING_ROWS: usize = super::PENDING_ROWS as usize;
    pub const PENDING_INTS: usize = super::PENDING_INTS as usize;
    pub const ENEMY_PLAY_ROWS: usize = super::ENEMY_PLAY_ROWS as usize;
    pub const ENEMY_PLAY_INTS: usize = super::ENEMY_PLAY_INTS as usize;
    pub const QUEUE_SLOTS: usize = super::QUEUE_SLOTS as usize;
    pub const DECK_SIZE: usize = super::DECK_SIZE as usize;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crsim_core::pathfinding::grid::tile_map::{CELL_UNITS, TileMap};

    #[test]
    fn sizes_are_the_schema_s() {
        let map = TileMap::standard_1v1();
        assert_eq!(TILE_UNITS, 2 * CELL_UNITS);
        assert_eq!(COLS, map.width() / 2);
        assert_eq!(ROWS, map.height() / 2);
        assert_eq!(WIDTH_UNITS, map.width_units());
        assert_eq!(HEIGHT_UNITS, map.height_units());
        assert_eq!((SEAT_INTS, ACTIONS, ENTITY_INTS, FIRST_ABILITY), (7024, 2307, 34, 2305));
        assert_eq!(H_ENEMY_SEEN_EVOLUTION_NEED + DECK_SIZE as usize, 216);
        assert_eq!(refusal_code(Refusal::AbilityDisabled), 15);
    }
}
