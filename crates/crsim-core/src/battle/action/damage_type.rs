//! A damage type row built for one owner: its switches, the actions it runs and its damage
//! pipeline.

use serde::Serialize;

use super::battle_action::ActionId;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::rarity_table::RarityTable;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "DamageType", rename_all = "camelCase")]
pub struct DamageType {
    pub name: String,
    pub enable_level_scaling: bool,
    pub enable_protection: bool,
    pub enable_damage_multiplier: bool,
    pub enable_damage_on_hit: bool,
    pub acquire_damage_id: bool,
    pub action_on_source: Option<ActionId>,
    pub action_on_target: Option<ActionId>,
}

impl DamageType {
    /// `DamageType.builder()`: every switch on, no actions.
    pub fn builder(name: impl Into<String>) -> DamageType {
        DamageType {
            name: name.into(),
            enable_level_scaling: true,
            enable_protection: true,
            enable_damage_multiplier: true,
            enable_damage_on_hit: true,
            acquire_damage_id: true,
            action_on_source: None,
            action_on_target: None,
        }
    }

    pub fn pipeline(
        &self,
        amount: i32,
        target_takes_no_damage: bool,
        has_source_object: bool,
        rarity: Option<&RarityTable>,
        packed_level: i32,
    ) -> i32 {
        self.pipeline_protected(amount, target_takes_no_damage, has_source_object, rarity, packed_level, |a| a)
    }

    pub fn pipeline_protected(
        &self,
        mut amount: i32,
        target_takes_no_damage: bool,
        has_source_object: bool,
        rarity: Option<&RarityTable>,
        packed_level: i32,
        protection: impl FnOnce(i32) -> i32,
    ) -> i32 {
        if target_takes_no_damage {
            return 0;
        }
        if self.enable_level_scaling {
            amount = level_scaling::scale(
                &ScalingGlobals::standard(),
                amount,
                packed_level,
                ScalingMode::CardDamage,
                rarity,
            );
        }
        if self.enable_protection {
            amount = protection(amount).max(0);
        }
        if self.enable_damage_multiplier && has_source_object {
            amount = amount.max(0);
        }
        amount
    }
}
