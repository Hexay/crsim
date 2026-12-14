//! The attack range and minimum range of a targeting component, centre to target edge.

use super::attack_sequence_entry::AttackSequenceEntry;
use super::targeting_config::TargetingConfig;
use super::targeting_state::TargetingState;
use crate::pathfinding::grid::pathfinding_globals;
use crate::pathfinding::grid_entities::GridEntities;

pub const CONTACT_RANGE: i32 = 250;
pub const CONTACT_RANGE_TYPE: i32 = 3;

pub fn attack_range(t: &TargetingState, w: &impl GridEntities) -> i32 {
    if let Some(reference) = t.reference
        && w.grid(reference).entity_type == CONTACT_RANGE_TYPE
    {
        return CONTACT_RANGE;
    }
    let cfg = &t.config;
    let mut range;
    if t.special_load_pending {
        range = cfg.special_range;
    } else {
        range = cfg.range;
        if let Some(entry) = sequence_entry(t, cfg)
            && entry.range_override != AttackSequenceEntry::NO_OVERRIDE
        {
            range = entry.range_override;
        }
    }
    if pathfinding_globals::ADD_CHARACTER_RANGE_TO_RADIUS {
        range += cfg.collision_radius;
    }
    if pathfinding_globals::LOGIC_CHARACTER_CONTINUOUS_DAMAGE_ATTACK_CLOSER == 0 {
        return range;
    }
    if !t.movement_component_active {
        return range;
    }
    if cfg.attack_sequence_mode == 0 {
        return range;
    }
    if w.grid(t.owner).state != 1 {
        return range;
    }
    range - pathfinding_globals::LOGIC_CHARACTER_CONTINUOUS_DAMAGE_ATTACK_CLOSER
}

pub fn min_range(t: &TargetingState) -> i32 {
    let cfg = &t.config;
    let mut minimum = cfg.minimum_range;
    if let Some(entry) = sequence_entry(t, cfg)
        && entry.minimum_range_override != AttackSequenceEntry::NO_OVERRIDE
    {
        minimum = entry.minimum_range_override;
    }
    if minimum >= 1 && pathfinding_globals::ADD_CHARACTER_RANGE_TO_RADIUS {
        minimum += cfg.collision_radius;
    }
    minimum
}

pub fn attack_range_with_radius(t: Option<&TargetingState>, w: &impl GridEntities) -> i32 {
    match t {
        Some(t) if t.targeting_component_active => attack_range(t, w),
        _ => 0,
    }
}

/// An index past the end of the sequence is read anyway (`entry` answers none for it).
pub(crate) fn sequence_entry(
    t: &TargetingState,
    cfg: &TargetingConfig,
) -> Option<AttackSequenceEntry> {
    let index = t.attack_sequence_index;
    if index == TargetingState::NO_SEQUENCE_STEP {
        return None;
    }
    cfg.entry(cfg.step_id(index))
}
