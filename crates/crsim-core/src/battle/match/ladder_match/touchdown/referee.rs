// Native-derived.
//! Touchdown's referee (GoblinRef, kind 6): no components, it only counts down, unfreezes the field and walks off.

use crate::battle::battle_entity::IDS_PER_KIND;

pub const KIND_REFEREE: i32 = 6;
const STEP_MS: i32 = 50;
const WALK_X: i32 = 200;
/// The run countdown's value, before the step, on the tick that unfreezes the field (its 51st run tick).
const UNFREEZE_RUN_MS: i32 = 1000;
/// How far past the arena's right edge it walks before it is removed.
const OFF_ARENA_X: i32 = 2500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Referee {
    pub id: i32,
    pub x: i32,
    pub y: i32,
    appear_ms: i32,
    run_ms: i32,
}

impl Referee {
    /// The `n`th referee of the match at the arena's centre.
    pub(super) fn new(n: i32, x: i32, y: i32, appear_ms: i32, run_ms: i32) -> Self {
        Referee { id: KIND_REFEREE * IDS_PER_KIND + n, x, y, appear_ms, run_ms }
    }

    /// One tick (libg 0x12b3364), the tick it is spawned included; true on the tick it unfreezes the field.
    pub(super) fn tick(&mut self) -> bool {
        if self.appear_ms >= 1 {
            self.appear_ms -= STEP_MS;
            return false;
        }
        let before = self.run_ms;
        self.run_ms -= STEP_MS;
        if self.run_ms <= 0 {
            self.x += WALK_X;
        }
        (UNFREEZE_RUN_MS..UNFREEZE_RUN_MS + STEP_MS).contains(&before)
    }

    pub(super) fn gone(&self, arena_width: i32) -> bool {
        self.x > arena_width + OFF_ARENA_X
    }
}
