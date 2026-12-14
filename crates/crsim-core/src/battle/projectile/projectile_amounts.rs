//! A projectile's damage at a level, and the crown-tower damage from it.

use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::target::direct_hit;

use super::projectile_data::ProjectileData;

pub fn damage(globals: &ScalingGlobals, data: &ProjectileData, packed_level: i32) -> i32 {
    level_scaling::scale(globals, data.damage, packed_level, data.damage_mode, Some(&data.rarity))
}

pub fn tower_damage(globals: &ScalingGlobals, data: &ProjectileData, packed_level: i32) -> i32 {
    direct_hit::crown_tower_damage(
        data.crown_tower_damage_percent,
        damage(globals, data, packed_level),
    )
}
