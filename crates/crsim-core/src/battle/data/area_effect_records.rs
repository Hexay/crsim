//! The area effects of the battle, built from the area effect objects table and the shapes it
//! names. Split: `area_effect_records/refusals.rs` (what a built row
//! refuses), `shapes.rs` (the shapes it names) and `actions.rs` (its hit action and damage type
//! tests).

mod actions;
mod refusals;
mod shapes;

use crsim_tables::num_parse::trim;

use super::battle_records::BattleRecords;
use super::failure::{Built, check_argument};
use super::row_reader::{action_name, inline_action_name, rarity, set, sets, with_unread};
use crate::battle::unit::area_effect_data::AreaEffectData;

const AREA_EFFECT_OBJECTS: &str = "area_effect_objects";

const SHAPES: &str = "shapes";

/// The columns of an area effect the battle does not model: a row that sets one is refused.
const UNMODELLED_AREA_EFFECT_COLUMNS: &[&str] = &[
    "Boost",
    "BuffTimeIncreasePerLevel",
    "BuffTimeIncreaseAfterTournamentCap",
    "AliveIfTrue",
    "Tags",
    "LifeDurationIncreasePerLevel",
    "LifeDurationIncreaseAfterTournamentCap",
    "MinPushback",
];

/// The fields of a damage type the filter form deals as it is held for.
const DAMAGE_TYPE_FIELDS: &[&str] = &["BaseDamage", "TowerDamage", "Effect", "BuildingDamage"];

/// The columns of an area effect's row that only show something.
const PRESENTATION_AREA_EFFECT_COLUMNS: &[&str] = &[
    "StatsTags",
    "DeflectedProjectileEffect",
    "DeflectionFBEffect",
    "ExportName",
    "FileName",
    "HitEffect",
    "LoopingEffect",
    "NoFollowObjectEffect",
    "ParentLoopingEffectToSelf",
    "OneShotEffect",
    "ScaledEffect",
    "ScaledEffectFollowAeO",
    "SpawnDeployBaseAnim",
    "SpawnEffect",
];

/// The columns no battle logic reads; BuffNumber and SpawnMaxRadius are never looked up.
const INERT_AREA_EFFECT_COLUMNS: &[&str] = &["Name", "Base", "BuffNumber", "SpawnMaxRadius"];

/// The columns whose role is not yet established: none now.
const PENDING_AREA_EFFECT_COLUMNS: &[&str] = &[];

#[derive(Debug, Default)]
pub struct AreaEffectRecords {}

impl AreaEffectRecords {
    pub fn new() -> Self {
        AreaEffectRecords::default()
    }

    /// An area effect from the area effect objects table. A starting or life-end action written
    /// inline is the actions table's row named after the area effect and the column.
    pub fn area_effect(&self, records: &BattleRecords, name: &str) -> Built<AreaEffectData> {
        let tables = records.tables();
        let table = tables.table(AREA_EFFECT_OBJECTS)?;
        check_argument(table.has(name), || {
            format!("the game tables have no area effect {name}")
        })?;
        let row = table.row(name)?.tracking();
        let mut unmodelled: Vec<String> = Vec::new();
        for column in UNMODELLED_AREA_EFFECT_COLUMNS {
            // An AliveIfTrue of the constant `true` never ends the effect (craft MEK, ronin_crazy_2).
            let always_alive = *column == "AliveIfTrue" && trim(&row.string(column)?) == "true";
            if sets(&row, column)
                && !(*column == "Tags" && actions::presentation_tags(&row)?)
                && !always_alive
            {
                unmodelled.push((*column).to_owned());
            }
        }
        // The filter form: a row that names a filter and neither hit switch; a shaped row only
        // when it names no damage type column either.
        let filter_hits = (!sets(&row, "Shape") || !sets(&row, "DamageType"))
            && sets(&row, "Filter")
            && !row.bool("HitsAir")?
            && !row.bool("HitsGround")?;
        let opt = |column: &str| -> Built<Option<String>> {
            let value = row.string(column)?;
            Ok((!value.is_empty()).then_some(value))
        };
        // Field order is the order the reads and refusals happen in.
        let data = AreaEffectData {
            name: row.name().to_owned(),
            rarity: rarity(&row.string("Rarity")?)?,
            life_duration_ms: row.int_value("LifeDuration")?,
            radius: row.int_value("Radius")?,
            max_radius: row.int_value("MaxRadius")?,
            hit_speed_ms: row.int_value("HitSpeed")?,
            hit_speed_offset_ms: row.int_value("HitSpeedOffset")?,
            damage: if filter_hits {
                0
            } else {
                row.int_value("Damage")?
            },
            crown_tower_damage_percent: row.int_value("CrownTowerDamagePercent")?,
            hits_air: row.bool("HitsAir")?,
            hits_ground: row.bool("HitsGround")?,
            only_enemies: row.bool("OnlyEnemies")?,
            ignore_buildings: row.bool("IgnoreBuildings")?,
            affects_hidden: row.bool("AffectsHidden")?,
            controls_buff: row.bool("ControlsBuff")?,
            pushback: row.int_value("Pushback")?,
            pushback_all: row.bool("PushbackAll")?,
            relative_pushback: row.bool("RelativePushback")?,
            continuous_pushback: row.bool("ContinuousPushback")?,
            maximum_targets: row.int_value("MaximumTargets")?,
            shared_damage: row.bool("SharedDamage")?,
            on_starting_action: inline_action_name(tables, &row, "OnStartingAction")?,
            on_life_time_end_action: inline_action_name(tables, &row, "OnLifeTimeEndAction")?,
            buff: opt("Buff")?,
            buff_time_ms: row.int_value("BuffTime")?,
            cap_buff_time_to_area_effect_time: row.bool("CapBuffTimeToAreaEffectTime")?,
            only_own_troops: row.bool("OnlyOwnTroops")?,
            spawn_area_effect_object: opt("SpawnAreaEffectObject")?,
            projectile: opt("Projectile")?,
            hit_biggest_targets: row.bool("HitBiggestTargets")?,
            projectile_start_height: row.int_value("ProjectileStartHeight")?,
            // On unless the row turns it off.
            target_projectiles: !row.has("TargetProjectiles") || row.bool("TargetProjectiles")?,
            cloning: row.bool("Clone")?,
            on_hit_action: action_name(&row, "OnHitAction")?,
            one_hit_per_target: row.bool("OneHitPerTarget")?,
            on_hit_self_action: action_name(&row, "OnHitSelfAction")?,
            expire_on_trigger: row.bool("ExpireOnTrigger")?,
            follows_parent: row.string("FollowBehaviour")? == "FollowParent",
            follows_target: row.string("FollowBehaviour")? == "FollowTarget",
            deflects_projectiles: row.bool("DeflectProjectilesEnabled")?,
            stop_on_deflect: row.bool("StopOnDeflect")?,
            spawn_character: if set(&row, "SpawnCharacter") {
                Some(row.string("SpawnCharacter")?)
            } else {
                None
            },
            spawn_interval_ms: row.int_value("SpawnInterval")?,
            spawn_initial_delay_ms: row.int_value("SpawnInitialDelay")?,
            spawn_time_ms: row.int_value("SpawnTime")?,
            spawn_max_count: row.int_value("SpawnMaxCount")?,
            spawn_min_radius: row.int_value("SpawnMinRadius")?,
            spawn_angle_shift: row.int_value("SpawnAngleShift")?,
            spawn_randomize_sequence: row.bool("SpawnRandomizeSequence")?,
            spawn_clones: row.bool("SpawnClones")?,
            stay_after_parent_dies: row.bool("StayAfterParentDies")?,
            link_to_instigator_life: row.bool("LinkToInstigatorLife")?,
            shaped: sets(&row, "Shape"),
            filter: if (sets(&row, "Shape") || filter_hits) && sets(&row, "Filter") {
                Some(row.string("Filter")?)
            } else {
                None
            },
            filter_hits,
            typed_damage: if filter_hits {
                actions::area_damage_type(records, &row, &mut unmodelled)?
            } else {
                None
            },
            shape_width: 0,
            shape_height: 0,
            shape_radius: 0,
            damage_type: None,
            unmodelled_columns: Vec::new(),
        };
        let data = refusals::refuse_unmodelled(tables, &row, data, &mut unmodelled)?;
        Ok(AreaEffectData {
            unmodelled_columns: with_unread(
                unmodelled,
                &row,
                PRESENTATION_AREA_EFFECT_COLUMNS,
                INERT_AREA_EFFECT_COLUMNS,
                PENDING_AREA_EFFECT_COLUMNS,
            ),
            ..data
        })
    }
}
