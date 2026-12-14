//! The character buffs of the battle, built from the character buffs table or an inline buff row.
//! Split: the column tests are in `buff_records/hooks.rs`.

mod hooks;
mod per_hit;

use crsim_tables::battle::data::game_tables::GameTables;

use self::hooks::{hook_action, inert_damage_reduction_action, modelled_buff_tags, read_hook};
use super::failure::{Built, check_argument};
use super::row_reader::{rarity, sets, tag_bits};
use crate::battle::unit::buff_data::BuffData;

const CHARACTER_BUFFS: &str = "character_buffs";

/// The columns of a buff the battle reads.
const MODELLED_BUFF_COLUMNS: &[&str] = &[
    "Name",
    "Rarity",
    "DamageMultiplier",
    "CharacterCrownTowerDamagePercent",
    "Invisible",
    "NotCloned",
    "HealPerSecond",
    "AllowedOverHealPerc",
    "SpeedMultiplier",
    "HitSpeedMultiplier",
    "SpawnSpeedMultiplier",
    "HitFrequency",
    "DamagePerSecond",
    "CrownTowerDamagePerHit",
    "CrownTowerDamagePercent",
    "BuildingDamagePercent",
    "HitTickFromSource",
    "AttractPercentage",
    "LateralPushPercentage",
    "PushMassFactor",
    "PushSpeedFactor",
    "AttractMinAngle",
    "AttractMaxAngle",
    "ControlledByParent",
    "EnableStacking",
    "PlayerSpecificBuff",
    "CastIdSpecificBuff",
    "NoEffectToCrownTowers",
    "IgnoreBuildings",
    "DeathSpawn",
    "DeathSpawnCount",
    "DeathSpawnRadius",
    "DeathSpawnSameLocation",
    "DeathSpawnIsEnemy",
    "DeathSpawnDeployDelay",
    "OtherBuffDeathSpawnAllowed",
    "LockTarget",
    "AddAsIndividualBuff",
    "AliveIfTrue",
    "DamageReduction",
    "IgnorePushBack",
    "Clone",
    "AttachedInheritAs",
    "OverrideChargeRange",
    "OverrideProjectile",
    "RemoveOnAttack",
    "SpawnObject",
    "SpawnStartTime",
    "SpawnInterval",
    "SpawnLimit",
    "SpawnNumber",
    "SpawnPauseTime",
    "SpawnerAliveRequired",
    "Base",
    "Damage",
    "Heal",
];

/// The columns of a buff that only show something: its effects, icons, filters and sounds.
const PRESENTATION_BUFF_COLUMNS: &[&str] = &[
    "AudioPitchModifier",
    "ContinuousEffect",
    "DeathEffectOverride",
    "Effect",
    "EffectScale",
    "FilterAffectsTransformation",
    "FilterExportName",
    "FilterFile",
    "FilterInheritLifeDuration",
    "HideEffectWhenUnderground",
    "HitEffect",
    "IconExportName",
    "IconFileName",
    "LoopContinuousEffect",
    "MarkEffect",
    "PreContinuousEffect",
    "PreContinuousEffectExclusiveTime",
    "ProjectileEffect",
    "RemoveEffect",
    "Scale",
    // 17.456's Scale (ElectroGiant_EV1_Pulse_Debuff: 16.635 Scale 80); display size only.
    "ScaleExpression",
    "ShadowAlpha",
    "StatsTags",
    "SwitchTeamContinuosEffect",
    "TID",
    "TopEffect",
    "TopEffectDisabledForAttachedCharacters",
    "TopEffectVerticalOffset",
    "UNUSED0",
];

/// The tags a buff may set; any other is refused.
const MODELLED_BUFF_TAGS: &[&str] = &[
    "NO_PUSHED_BY_ENEMY",
    "NO_PUSHED_BY_ALLY",
    "UNIT_CUSTOM_TAG_1",
    "IGNORE_RANGE_EXTENSION_TO_KEEP_TARGET",
    "NO_DAMAGE",
    "ABILITY_PENDING",
    "UNKILLABLE",
    "NO_ATTACK",
    "NO_MOVE_ALLOW_ATTRACT",
];

/// 17.456 only (BarbarianKing_Stun_special_no_reset): read in the same tag word as a capture's hold.
const MODELLED_BUFF_TAGS_17456: &[&str] = &["NO_MOVE", "NO_SUMMON"];

/// The actions a buff schedules on its carrier as an instance is listed, removed and refreshed.
const BUFF_HOOK_COLUMNS: &[&str] = &["OnStartAction", "OnRemoveAction", "OnStackedAction"];

#[derive(Debug, Default)]
pub struct BuffRecords {}

impl BuffRecords {
    pub fn new() -> Self {
        BuffRecords::default()
    }

    /// A character buff from the character buffs table, or the inline buff row of that name.
    /// Every set column neither read nor presentation is listed as not modelled, and so is a
    /// hook action written inline rather than naming a row.
    pub fn buff(&self, tables: &GameTables, name: &str) -> Built<BuffData> {
        let table = tables.table(CHARACTER_BUFFS)?;
        let row = if table.has(name) {
            Some(table.row(name)?)
        } else {
            tables.inline_buff(name)
        };
        check_argument(row.is_some(), || {
            format!("the game tables have no buff {name}")
        })?;
        let row = row.expect("checked");
        let mut unmodelled = Vec::new();
        for column in row.columns().keys() {
            let c = column.as_str();
            if !MODELLED_BUFF_COLUMNS.contains(&c)
                && !PRESENTATION_BUFF_COLUMNS.contains(&c)
                && sets(row, c)
                && !inert_damage_reduction_action(tables, row, c)?
                && !modelled_buff_tags(tables, row, c)?
                && !(BUFF_HOOK_COLUMNS.contains(&c) && read_hook(tables, row, c))
            {
                unmodelled.push(column.clone());
            }
        }
        // Column order doesn't matter: the sort below fixes it.
        for column in BUFF_HOOK_COLUMNS {
            let value = row.value(column);
            if value.is_some_and(|v| v.is_object()) && !read_hook(tables, row, column) {
                unmodelled.push((*column).to_owned());
            }
        }
        unmodelled.sort();
        let opt = |column: &str| -> Built<Option<String>> {
            Ok(if sets(row, column) {
                Some(row.string(column)?)
            } else {
                None
            })
        };
        let per_hit = per_hit::per_hit(row)?;
        let over_heal = match &per_hit {
            Some((_, max_heal_percent)) => *max_heal_percent,
            None => row.int_value("AllowedOverHealPerc")?,
        };
        Ok(BuffData {
            name: row.name().to_owned(),
            rarity: rarity(&row.string("Rarity")?)?,
            speed_multiplier: row.int_value("SpeedMultiplier")?,
            hit_speed_multiplier: row.int_value("HitSpeedMultiplier")?,
            damage_multiplier: row.int_value("DamageMultiplier")?,
            spawn_speed_multiplier: row.int_value("SpawnSpeedMultiplier")?,
            hit_frequency: row.int_value("HitFrequency")?,
            damage_per_second: row.int_value("DamagePerSecond")?,
            crown_tower_damage_per_hit: row.int_value("CrownTowerDamagePerHit")?,
            crown_tower_damage_percent: row.int_value("CrownTowerDamagePercent")?,
            character_crown_tower_damage_percent: row
                .int_value("CharacterCrownTowerDamagePercent")?,
            building_damage_percent: row.int_value("BuildingDamagePercent")?,
            hit_tick_from_source: row.bool("HitTickFromSource")?,
            attract_percentage: row.int_value("AttractPercentage")?,
            lateral_push_percentage: row.int_value("LateralPushPercentage")?,
            push_mass_factor: row.int_value("PushMassFactor")?,
            push_speed_factor: row.int_value("PushSpeedFactor")?,
            attract_min_angle: row.int_value("AttractMinAngle")?,
            attract_max_angle: row.int_value("AttractMaxAngle")?,
            controlled_by_parent: row.bool("ControlledByParent")?,
            enable_stacking: row.bool("EnableStacking")?,
            player_specific_buff: row.bool("PlayerSpecificBuff")?,
            cast_id_specific_buff: row.bool("CastIdSpecificBuff")?,
            no_effect_to_crown_towers: row.bool("NoEffectToCrownTowers")?,
            ignore_buildings: row.bool("IgnoreBuildings")?,
            death_spawn: opt("DeathSpawn")?,
            death_spawn_count: row.int_value("DeathSpawnCount")?,
            death_spawn_radius: row.int_value("DeathSpawnRadius")?,
            death_spawn_same_location: row.bool("DeathSpawnSameLocation")?,
            death_spawn_is_enemy: row.bool("DeathSpawnIsEnemy")?,
            death_spawn_deploy_delay: row.bool("DeathSpawnDeployDelay")?,
            other_buff_death_spawn_allowed: row.bool("OtherBuffDeathSpawnAllowed")?,
            invisible: row.bool("Invisible")?,
            not_cloned: row.bool("NotCloned")?,
            heal_per_second: row.int_value("HealPerSecond")?,
            allowed_over_heal_percent: over_heal,
            lock_target: row.bool("LockTarget")?,
            add_as_individual_buff: row.bool("AddAsIndividualBuff")?,
            alive_if_true: opt("AliveIfTrue")?,
            damage_reduction: row.int_value("DamageReduction")?,
            ignore_push_back: row.bool("IgnorePushBack")?,
            clone_buff: row.bool("Clone")?,
            attached_inherit_as: opt("AttachedInheritAs")?,
            game_tags_to_set: tag_bits(tables, &row.string("GameTagsToSet")?)?,
            override_charge_range: row.int_value("OverrideChargeRange")?,
            override_projectile: opt("OverrideProjectile")?,
            remove_on_attack: row.bool("RemoveOnAttack")?,
            on_start_action: hook_action(tables, row, "OnStartAction")?,
            on_remove_action: hook_action(tables, row, "OnRemoveAction")?,
            on_stacked_action: hook_action(tables, row, "OnStackedAction")?,
            spawn_object: opt("SpawnObject")?,
            spawn_start_time_ms: row.int_value("SpawnStartTime")?,
            spawn_interval_ms: row.int_value("SpawnInterval")?,
            spawn_limit: row.int_value("SpawnLimit")?,
            spawn_number: row.int_value("SpawnNumber")?,
            spawn_pause_time_ms: row.int_value("SpawnPauseTime")?,
            spawner_alive_required: row.bool("SpawnerAliveRequired")?,
            unmodelled_columns: unmodelled,
            per_hit: per_hit.map(|(p, _)| p),
        })
    }
}
