//! A unit's attack sequence as the loader leaves it: the entries, their order and the mode.

use std::sync::Arc;

use serde::Serialize;

use crate::battle::projectile::projectile_data::ProjectileData;
use crate::pathfinding::target::attack_sequence_entry::AttackSequenceEntry;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "AttackSequence", rename_all = "camelCase")]
pub struct AttackSequence {
    pub mode: i32,
    pub order: Vec<i32>,
    pub entries: Vec<Entry>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "AttackSequence$Entry",
    rename_all = "camelCase"
)]
pub struct Entry {
    pub damage: i32,
    pub projectile: Option<Arc<ProjectileData>>,
    pub variable_damage_time: i32,
    pub hit_speed_multiplier: i32,
    pub custom_range: i32,
    pub custom_sight_range: i32,
    pub custom_minimum_range: i32,
    pub custom_projectile_start_z: i32,
    pub custom_projectile_start_radius: i32,
    pub melee_pushback: i32,
    pub melee_pushback_all: bool,
    pub do_attack_action: Option<String>,
    pub custom_first_projectile: Option<Arc<ProjectileData>>,
    pub custom_multiple_targets: i32,
    pub custom_remember_multiple_targets: i32,
    pub custom_on_attack_action: Option<String>,
    pub attack_start_delay: i32,
    pub custom_buff_on_damage: Option<String>,
    pub custom_buff_on_damage_time: i32,
    // 17.456-only fields stay out of the census unless set (16.635 has none).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub additional_on_normal_attack_action: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub additional_on_special_attack_action: Option<String>,
    #[serde(skip_serializing_if = "Entry::row_damage")]
    pub damage_special_override: i32,
}

impl Entry {
    pub const ROW_BUFF_ON_DAMAGE_TIME: i32 = -1;

    pub const ROW_DAMAGE: i32 = -1;

    fn row_damage(value: &i32) -> bool {
        *value == Self::ROW_DAMAGE
    }

    pub fn overrides_more(&self) -> bool {
        self.variable_damage_time != 0
    }

    pub fn targeting_entry(&self) -> AttackSequenceEntry {
        AttackSequenceEntry {
            range_override: self.custom_range,
            minimum_range_override: self.custom_minimum_range,
            sight_range_override: self.custom_sight_range,
            hit_speed_multiplier: self.hit_speed_multiplier,
            multiple_targets_override: self.custom_multiple_targets,
            remember_multiple_targets: self.custom_remember_multiple_targets,
            attack_start_delay: self.attack_start_delay,
        }
    }
}

impl AttackSequence {
    pub const MODE_NONE: i32 = 0;

    pub const MODE_STATIC_LOOP: i32 = 1;

    pub const MODE_HITTIME: i32 = 3;

    pub const MODE_MANUAL: i32 = 4;

    /// The sequence of a row without one: one element, no entry read.
    pub fn none() -> AttackSequence {
        AttackSequence {
            mode: Self::MODE_NONE,
            order: vec![0],
            entries: Vec::new(),
        }
    }

    pub fn targeting_entries(&self) -> Vec<AttackSequenceEntry> {
        self.entries.iter().map(Entry::targeting_entry).collect()
    }

    pub fn replaces_attack(&self) -> bool {
        self.order.len() >= 2
    }

    pub fn window_at(&self, attack_timer_ms: i32) -> i32 {
        let mut left = attack_timer_ms;
        for index in 0..self.order.len() {
            left -= self.entry_at(index as i32).variable_damage_time;
            if left < 0 {
                return index as i32;
            }
        }
        self.order.len() as i32 - 1
    }

    /// The entry the order names at an index. Panics for an index out of range.
    pub fn entry_at(&self, index: i32) -> &Entry {
        &self.entries[self.order[index as usize] as usize]
    }
}
