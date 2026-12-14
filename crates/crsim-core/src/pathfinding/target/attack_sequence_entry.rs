//! One step of a unit's attack sequence: five overrides (-1 disables one), the hit speed multiplier
//! in percent and the start delay. `Default` is all zero.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttackSequenceEntry {
    pub range_override: i32,
    pub minimum_range_override: i32,
    pub sight_range_override: i32,
    pub hit_speed_multiplier: i32,
    pub multiple_targets_override: i32,
    pub remember_multiple_targets: i32,
    pub attack_start_delay: i32,
}

impl AttackSequenceEntry {
    pub const NO_OVERRIDE: i32 = -1;
    pub const DEFAULT_HIT_SPEED_MULTIPLIER: i32 = 100;

    /// The four-argument constructor: keeps the owner's targets and remembering, no start delay.
    pub fn new(
        range_override: i32,
        minimum_range_override: i32,
        sight_range_override: i32,
        hit_speed_multiplier: i32,
    ) -> Self {
        AttackSequenceEntry {
            range_override,
            minimum_range_override,
            sight_range_override,
            hit_speed_multiplier,
            multiple_targets_override: Self::NO_OVERRIDE,
            remember_multiple_targets: Self::NO_OVERRIDE,
            attack_start_delay: 0,
        }
    }

    pub fn none() -> Self {
        AttackSequenceEntry::new(
            Self::NO_OVERRIDE,
            Self::NO_OVERRIDE,
            Self::NO_OVERRIDE,
            Self::DEFAULT_HIT_SPEED_MULTIPLIER,
        )
    }
}
