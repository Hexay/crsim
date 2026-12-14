//! What one damage event did to a hit-points object: whether it landed, the hit points it took,
//! whether it killed, and whether the bookkeeping let it through.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DamageResult {
    pub landed: bool,
    pub applied: i32,
    pub died: bool,
    pub accepted: bool,
}

impl DamageResult {
    pub const NOTHING: DamageResult = DamageResult {
        landed: false,
        applied: 0,
        died: false,
        accepted: false,
    };

    /// Refused by a subtraction because the battle has ended: nothing taken, but accepted.
    pub const ENDED: DamageResult = DamageResult {
        landed: false,
        applied: 0,
        died: false,
        accepted: true,
    };

    /// The three-argument constructor: accepted exactly when it landed.
    pub const fn new(landed: bool, applied: i32, died: bool) -> Self {
        DamageResult {
            landed,
            applied,
            died,
            accepted: landed,
        }
    }
}
