//! A base stat at a level: card stats by the rarity's multiplier, tower stats by a multiplier
//! compounded once per step. Every product is 32-bit and every division truncates.

use super::packed_level;
use super::rarity_table::RarityTable;
use super::scaling_globals::ScalingGlobals;
use super::scaling_mode::ScalingMode;

const LARGE_MULTIPLIER: i32 = 100_000;

/// `rarity` None: card stats stay at the base and the tower cap is the start level itself.
pub fn scale(
    globals: &ScalingGlobals,
    base: i32,
    packed_level: i32,
    mode: ScalingMode,
    rarity: Option<&RarityTable>,
) -> i32 {
    let steps = packed_level::steps(packed_level);
    if let Some(rarity) = rarity.filter(|_| mode.card()) {
        if steps == 0 {
            return base;
        }
        if steps < 0 {
            // Below the first level the reference reads ahead of the multipliers: a base of 0
            // stays 0, any other base is not modelled.
            if base == 0 {
                return 0;
            }
            std::panic::panic_any(crsim_tables::Refusal::new(format!(
                "a stat of {base} scaled as a card's at {steps} steps, below its rarity's first \
                 level, which reads ahead of the rarity's multipliers, is not modelled"
            )));
        }
        return base.wrapping_mul(rarity.multiplier(steps - 1)) / 100;
    }
    // Below the first level the tower rules compound nothing and give the base.
    let cap = globals.tower_scaling_start_exp_level - rarity.map_or(0, |r| r.relative_level);
    let percentages = globals.percentages(mode);
    let mut multiplier = 100;
    for step in 0..steps {
        let percent = 100
            + if step == cap - 1 {
                percentages.at_cap
            } else if step < cap {
                percentages.per_level
            } else {
                percentages.after_cap
            };
        if multiplier < LARGE_MULTIPLIER {
            multiplier = percent.wrapping_mul(multiplier) / 100;
        } else {
            multiplier = percent.wrapping_mul(((multiplier as u32) / 100) as i32);
        }
    }
    base.wrapping_mul(multiplier) / 100
}

/// The king's mode for a summoner, a princess tower's for a summoner tower, else the card mode.
pub fn hitpoints(
    globals: &ScalingGlobals,
    hitpoints: i32,
    packed_level: i32,
    rarity: Option<&RarityTable>,
    summoner: bool,
    summoner_tower: bool,
) -> i32 {
    let mode = if summoner {
        ScalingMode::KingHitpoints
    } else if summoner_tower {
        ScalingMode::TowerHitpoints
    } else {
        ScalingMode::CardHitpoints
    };
    scale(globals, hitpoints, packed_level, mode, rarity)
}

/// As `hitpoints`; a card whose damage scales to nothing deals its projectile's damage instead
/// when that is at least 1. `projectile_damage` is optional and read lazily.
#[allow(clippy::too_many_arguments)]
pub fn damage(
    globals: &ScalingGlobals,
    damage: i32,
    packed_level: i32,
    rarity: Option<&RarityTable>,
    summoner: bool,
    summoner_tower: bool,
    projectile_damage: Option<&dyn Fn() -> i32>,
) -> i32 {
    if summoner {
        return scale(
            globals,
            damage,
            packed_level,
            ScalingMode::KingDamage,
            rarity,
        );
    }
    if summoner_tower {
        return scale(
            globals,
            damage,
            packed_level,
            ScalingMode::TowerDamage,
            rarity,
        );
    }
    let value = scale(
        globals,
        damage,
        packed_level,
        ScalingMode::CardDamage,
        rarity,
    );
    let Some(projectile_damage) = projectile_damage.filter(|_| value <= 0) else {
        return value;
    };
    let projectile = projectile_damage();
    if projectile < 1 { value } else { projectile }
}
