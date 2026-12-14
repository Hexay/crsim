//! How far a unit notices candidates: SightRange, which the active sequence step may override.

use super::attack_sequence_entry::AttackSequenceEntry;
use super::targeting_state::TargetingState;

const OVERRIDING_SEQUENCE_LENGTH: i32 = 2;

pub fn sight_range(t: &TargetingState) -> i32 {
    let cfg = &t.config;
    let mut range = cfg.sight_range;
    if cfg.attack_sequence_length >= OVERRIDING_SEQUENCE_LENGTH {
        // No NO_SEQUENCE_STEP check: an index of -1 reads the step id stored before the start.
        if let Some(entry) = cfg.entry(cfg.step_id(t.attack_sequence_index))
            && entry.sight_range_override != AttackSequenceEntry::NO_OVERRIDE
        {
            range = entry.sight_range_override;
        }
    }
    range
}
