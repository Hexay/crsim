//! The projectiles of the battle, built from the projectiles table.

use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::num_parse::trim;

use super::battle_records::BattleRecords;
use super::failure::{Built, Failure, check_argument};
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use super::row_reader::{PROJECTILES, action_name, inline_action_name, rarity, set, with_unread};
use crate::battle::projectile::projectile_data::ProjectileData;

/// Columns the impact does not model: the spell or shot is refused as it is cast or fired.
const UNMODELLED_PROJECTILE_COLUMNS: [&str; 3] = ["SpawnAxisX", "MinPushback", "DoDirectionalPushback"];

/// The target limit the loader stores for a row that leaves it empty.
const DEFAULT_MAXIMUM_TARGETS: i32 = 1000;

const PRESENTATION_PROJECTILE_COLUMNS: [&str; 32] = [
    "StatsTags",
    "AlwaysResetAnimation",
    "DeathEffect",
    "DragEffect",
    "ExportName",
    "FileName",
    "HitEffect",
    "HitSoundWhenParentAlive",
    "PingpongDeathEffect",
    "PrefabAsset",
    "PrestigeExportName",
    "PrestigeExportName2",
    "PrestigeExportName3",
    "PrestigeRedExportName2",
    "PrestigeRedExportName3",
    "PrestigeSWF",
    "RedExportName",
    "RedShadowExportName",
    "Scale",
    "ShadowDisableRotate",
    "ShadowExportName",
    "ShakesShooter",
    "ShakesTargets",
    "SpawnDeployBaseAnim",
    "TargettedEffect",
    "TrailEffect",
    "FilteredHitEffects",
    "HitEffectFilters",
    "FilteredHitEffectOnlyIfNotShootersTarget",
    "MinimumLengthForVisualAngleCalculation",
    "UseFixedEffectSourcePosition",
    "DoEffectSourcePositionHeightCorrection",
];

const INERT_PROJECTILE_COLUMNS: [&str; 5] =
    ["Name", "Base", "PingpongMovingShooter", "use360Frames", "HideWhenDelayed"];

/// Columns whose role is not yet established: none now.
const PENDING_PROJECTILE_COLUMNS: [&str; 0] = [];

#[derive(Debug, Default)]
pub struct ProjectileRecords {}

/// The column's text when the row sets it, else None.
fn set_string(row: &GameRow, column: &str) -> Built<Option<String>> {
    Ok(if set(row, column) { Some(row.string(column)?) } else { None })
}

impl ProjectileRecords {
    pub fn new() -> Self {
        ProjectileRecords::default()
    }

    pub fn projectile(&self, records: &BattleRecords, name: &str) -> Built<ProjectileData> {
        let tables = records.tables();
        let table = tables.table(PROJECTILES)?;
        check_argument(table.has(name), || format!("the game tables have no projectile {name}"))?;
        let row = table.row(name)?.tracking();
        let r = &row;
        let mut data = ProjectileData {
            name: row.name().to_owned(),
            rarity: rarity(&row.string("Rarity")?)?,
            speed: row.int_value("Speed")?,
            gravity: row.int_value("Gravity")?,
            homing: row.bool("Homing")?,
            homing_time_ms: row.int_value("HomingTime")?,
            homing_min_distance: row.int_value("HomingMinDistance")?,
            damage: row.int_value("Damage")?,
            crown_tower_damage_percent: row.int_value("CrownTowerDamagePercent")?,
            damage_mode: damage_mode(&row.string("DamageScalingMode")?),
            radius: row.int_value("Radius")?,
            aoe_to_air: row.bool("AoeToAir")?,
            aoe_to_ground: row.bool("AoeToGround")?,
            only_enemies: row.bool("OnlyEnemies")?,
            projectile_radius: row.int_value("ProjectileRadius")?,
            projectile_range: row.int_value("ProjectileRange")?,
            check_collisions: row.bool("CheckCollisions")?,
            consider_z_distance: row.bool("ConsiderZDistance")?,
            always_apply_pushback: row.bool("AlwaysApplyPushback")?,
            min_distance: row.int_value("MinDistance")?,
            circle_scatter: row.string("Scatter")? == "Circle",
            line_scatter: row.string("Scatter")? == "Line",
            pushback: row.int_value("Pushback")?,
            spawn_character: set_string(r, "SpawnCharacter")?,
            // The loader stores at least one child for a row that names a spawned character.
            spawn_character_count: if set(r, "SpawnCharacter") {
                row.int_value("SpawnCharacterCount")?.max(1)
            } else {
                0
            },
            spawn_character_deploy_time_ms: row.int_value("SpawnCharacterDeployTime")?,
            deflected_character_spawn: set_string(r, "DeflectedCharacterSpawn")?,
            spawn_const_priority: row.bool("SpawnConstPriority")?,
            radius_y: row.int_value("RadiusY")?,
            projectile_radius_y: row.int_value("ProjectileRadiusY")?,
            projectile_start_extra_radius: row.int_value("ProjectileStartExtraRadius")?,
            pushback_all: row.bool("PushbackAll")?,
            spawn_projectile: set_string(r, "SpawnProjectile")?,
            // 17.456 only (census parity): BarbLogProjectile_crazy1/2 write it inline (crafts MEA, MEB).
            on_starting_action: if super::client_17_456::plays(tables.version()) {
                inline_action_name(tables, r, "OnStartingAction")?
            } else {
                action_name(r, "OnStartingAction")?
            },
            // The loader stores at least one link for a row that names a spawned projectile.
            spawn_chain: if set(r, "SpawnProjectile") {
                row.int_value("SpawnChain")?.max(1)
            } else {
                0
            },
            chain_is_new_projectile: row.bool("ChainIsNewProjectile")?,
            constant_height: row.int_value("ConstantHeight")?,
            target_buff: set_string(r, "TargetBuff")?,
            apply_buff_before_damage: row.bool("ApplyBuffBeforeDamage")?,
            apply_buff_even_if_immune_to_damage: row.bool("ApplyBuffEvenIfImmuneToDamage")?,
            buff_time_ms: row.int_value("BuffTime")?,
            buff_time_increase_per_level: row.int_value("BuffTimeIncreasePerLevel")?,
            maximum_targets: if set(r, "MaximumTargets") {
                row.int_value("MaximumTargets")?
            } else {
                DEFAULT_MAXIMUM_TARGETS
            },
            only_own_troops: row.bool("OnlyOwnTroops")?,
            spawn_count: row.int_value("SpawnCount")?,
            spawn_radius: row.int_value("SpawnRadius")?,
            chained_hit_radius: row.int_value("ChainedHitRadius")?,
            chained_hit_count: row.int_value("ChainedHitCount")?,
            pingpong_visual_time_ms: row.int_value("PingpongVisualTime")?,
            random_delay_ms: row.int_value("RandomDelay")?,
            on_hit_target_action: inline_action_name(tables, r, "OnHitTargetAction")?,
            on_target_reached_action: inline_action_name(tables, r, "OnTargetReachedAction")?,
            spawn_area_effect_object: set_string(r, "SpawnAreaEffectObject")?,
            flight_area_effect: false,
            ignore_reflected_attack: row.bool("IgnoreReflectedAttack")?,
            drag_back_speed: row.int_value("DragBackSpeed")?,
            drag_self_speed: row.int_value("DragSelfSpeed")?,
            drag_margin: row.int_value("DragMargin")?,
            drag_back_as_attractor: row.bool("DragBackAsAttractor")?,
            // The loader stores true for an empty column.
            allow_reset_target: !row.has("AllowResetTarget") || row.bool("AllowResetTarget")?,
            deflect_behaviour: deflect_behaviour(&row.string("DeflectBehaviour")?)?,
            deflect_radius: row.int_value("DeflectRadius")?,
            // The loader stores true for an empty column.
            deflect_group: !row.has("DeflectGroup") || row.bool("DeflectGroup")?,
            action_on_deflector: set_string(r, "ActionOnDeflector")?,
            custom_deflect_action: action_name(r, "CustomDeflectAction")?,
            use_custom_movement: row.bool("UseCustomMovement")?,
            spawn_axis_y: row.bool("SpawnAxisY")?,
            initial_collision_check_filter: if set(r, "InitialCollisionCheckFilter") {
                Some(records.filter(&row.string("InitialCollisionCheckFilter")?)?)
            } else {
                None
            },
            unmodelled_columns: Vec::new(),
        };
        let mut unmodelled: Vec<String> = UNMODELLED_PROJECTILE_COLUMNS
            .iter()
            .filter(|column| set(r, column))
            .map(|column| (*column).to_owned())
            .collect();
        // A spawned area effect refused with its row, or one that follows the projectile (made on
        // its first flight visit, not at its impact; 17.456 only, crafts MFA/MFN-MFT).
        if let Some(spawned) = &data.spawn_area_effect_object {
            let spawned = records.area_effect(spawned)?;
            let flies = spawned.follows_parent && super::client_17_456::plays(tables.version());
            if !spawned.unmodelled_columns.is_empty() || spawned.follows_parent && !flies {
                unmodelled.push("SpawnAreaEffectObject".to_owned());
            }
            data.flight_area_effect = flies;
        }
        // How many of a deflected spawn without a spawned character is not established.
        if data.deflected_character_spawn.is_some() && data.spawn_character.is_none() {
            unmodelled.push("DeflectedCharacterSpawn".to_owned());
        }
        // A hook's hooked flag's effect on a damage is not established.
        if data.drag_back_speed >= 1 && data.damage != 0 {
            unmodelled.push("Damage".to_owned());
        }
        // The target buff of a projectile that flies to a point buffs through its hits on the way.
        if data.target_buff.is_some() && data.homing_like() {
            unmodelled.insert(0, "TargetBuff".to_owned());
        }
        // The z-distance step's aim height is unknown for one that homes or flies to a point.
        if data.consider_z_distance && (data.homing || data.homing_like()) {
            unmodelled.push("ConsiderZDistance".to_owned());
        }
        data.unmodelled_columns = with_unread(
            unmodelled,
            r,
            &PRESENTATION_PROJECTILE_COLUMNS,
            &INERT_PROJECTILE_COLUMNS,
            &PENDING_PROJECTILE_COLUMNS,
        );
        Ok(data)
    }
}

/// The deflection flags a row names, separated by commas, as their bits.
fn deflect_behaviour(names: &str) -> Built<i32> {
    let mut bits = 0;
    for name in names.split(',') {
        bits |= match trim(name) {
            "" => 0,
            "NoDeflect" => ProjectileData::NO_DEFLECT,
            "InvertDirection" => ProjectileData::INVERT_DIRECTION,
            "CheckOnlyTargetPosition" => ProjectileData::CHECK_ONLY_TARGET_POSITION,
            "UseSpellsTowerDamageMul" => ProjectileData::USE_SPELLS_TOWER_DAMAGE_MUL,
            "IgnoreHeight" => ProjectileData::IGNORE_HEIGHT,
            other => {
                return Err(Failure::argument(format!("an unknown deflection flag: {other}")));
            }
        };
    }
    Ok(bits)
}

fn damage_mode(mode: &str) -> ScalingMode {
    match mode {
        "KingTower" => ScalingMode::KingDamage,
        "PrincessTower" => ScalingMode::TowerDamage,
        _ => ScalingMode::CardDamage,
    }
}
