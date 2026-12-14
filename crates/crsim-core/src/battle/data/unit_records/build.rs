//! UnitRecords.buildUnit. The struct literal's field order is the order the columns are read and so which refusal a row meets first.

use std::sync::Arc;

use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_tables::GameTables;

use super::ability::{ability, champion, starting_action_name};
use super::sequence::attack_sequence;
use super::unmodelled::{
    not_loaded, settle_unmodelled, sight_clip, unmodelled_columns, unmodelled_death_columns,
    with_attack_action, with_charge_action,
};
use super::{CHARACTERS, UnitRecords, global_id, unit_row};
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::failure::Built;
use crate::battle::data::row_reader::{
    action_name, inline_action_name, ints_of, names_of, rarity, set, tag_bits,
};
use crate::battle::data::client_17_456;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::unit::unit_data::UnitData;

/// The column's text, or None for an empty one.
fn text(row: &GameRow, column: &str) -> Built<Option<String>> {
    let value = row.string(column)?;
    Ok((!value.is_empty()).then_some(value))
}

/// The column's text when the row sets it, else None.
fn named(row: &GameRow, column: &str) -> Built<Option<String>> {
    Ok(if set(row, column) {
        Some(row.string(column)?)
    } else {
        None
    })
}

fn projectile(
    records: &BattleRecords,
    row: &GameRow,
    column: &str,
) -> Built<Option<Arc<ProjectileData>>> {
    let name = row.string(column)?;
    if name.is_empty() {
        Ok(None)
    } else {
        Ok(Some(records.projectile(&name)?))
    }
}

/// A unit hook's action row. Inline hooks are read on 17.456 only, so 16.635.8 keeps the
/// refusal (census parity); only chaos/crazy rows write them inline.
fn hook(tables: &GameTables, row: &GameRow, column: &str) -> Built<Option<String>> {
    if client_17_456::plays(tables.version()) {
        inline_action_name(tables, row, column)
    } else {
        action_name(row, column)
    }
}

/// A hook only 17.456 runs; 16.635.8 keeps it among the unmodelled columns (census parity).
fn hook_17456(tables: &GameTables, row: &GameRow, column: &str) -> Built<Option<String>> {
    if client_17_456::plays(tables.version()) { inline_action_name(tables, row, column) } else { Ok(None) }
}

/// A boolean column whose loader default is true: only a row that sets it false reads false.
fn default_true(row: &GameRow, column: &str) -> Built<bool> {
    Ok(!row.has(column) || row.bool(column)?)
}

pub(super) fn build_unit(records: &BattleRecords, name: &str) -> Built<UnitData> {
    let tables = records.tables();
    let row = unit_row(tables, name)?.tracking();
    let row = &row;
    let death_spawn = row.string("DeathSpawnCharacter")?;
    let death_projectile = row.string("DeathSpawnProjectile")?;
    let mut data = UnitData {
        name: row.name().to_owned(),
        speed: UnitRecords::loaded_speed(
            row.int_value("Speed")?,
            row.int_value("StopMovementAfterMS")?,
            row.int_value("WaitMS")?,
        ),
        range: row.int_value("Range")?,
        sight_range: row.int_value("SightRange")?,
        collision_radius: row.int_value("CollisionRadius")?,
        mass: UnitRecords::loaded_mass(row.int_value("Mass")?, row.int_value("CollisionRadius")?),
        hit_speed_ms: row.int_value("HitSpeed")?,
        load_time_ms: row.int_value("LoadTime")?,
        deploy_time_ms: row.int_value("DeployTime")?,
        attacks_ground: row.bool("AttacksGround")?,
        attacks_air: row.bool("AttacksAir")?,
        air: row.int_value("FlyingHeight")? > 0,
        building: row.bool("IsBuilding")?,
        // A building of the characters table answers contact by the buildings beside it.
        character_building: row.bool("IsBuilding")? && tables.table(CHARACTERS)?.has(name),
        king: row.bool("IsSummoner")?,
        summoner_tower: row.bool("IsSummonerTower")?,
        hitpoints: row.int_value("Hitpoints")?,
        damage: row.int_value("Damage")?,
        crown_tower_damage_percent: row.int_value("CrownTowerDamagePercent")?,
        rarity: rarity(&row.string("Rarity")?)?,
        projectile: projectile(records, row, "Projectile")?,
        custom_first_projectile: projectile(records, row, "CustomFirstProjectile")?,
        projectile_start_radius: row.int_value("ProjectileStartRadius")?,
        projectile_start_z: row.int_value("ProjectileStartZ")?,
        projectile_y_offset: row.int_value("ProjectileYOffset")?,
        multiple_projectiles: row.int_value("MultipleProjectiles")?,
        area_damage_radius: row.int_value("AreaDamageRadius")?,
        self_as_aoe_center: row.bool("SelfAsAoeCenter")?,
        override_attack_finish_time: row.bool("OverrideAttackFinishTime")?,
        attack_finish_time_ms: row.int_value("AttackFinishTime")?,
        reset_hit_timer_when_no_target: row.bool("ResetHitTimerWhenNoTarget")?,
        spawn_radius: row.int_value("SpawnRadius")?,
        spawn_angle_shift: row.int_value("SpawnAngleShift")?,
        flying_height: row.int_value("FlyingHeight")?,
        fly_direct_paths: row.bool("FlyDirectPaths")?,
        attached_can_take_damage: set(row, "AttachedCanTakeDamage") && row.bool("AttachedCanTakeDamage")?,
        spawn_pathfind_speed: row.int_value("SpawnPathfindSpeed")?,
        ingame_pathfind_speed: row.int_value("IngamePathfindSpeed")?,
        ingame_pathfind_visible: row.bool("IngamePathfindVisible")?,
        // Only whether the animation is named counts: an arrival with one deploys again.
        ingame_pathfind_stop_deploys: set(row, "IngamePathfindStopDeployBaseAnim"),
        group_projectiles: row.bool("GroupProjectiles")?,
        spawn_pathfind_morph: text(row, "SpawnPathfindMorph")?,
        spawn_pushback: row.int_value("SpawnPushback")?,
        spawn_pushback_radius: row.int_value("SpawnPushbackRadius")?,
        tile_size_override: row.int_value("TileSizeOverride")?,
        no_deploy_size_w: row.int_value("NoDeploySizeW")?,
        no_deploy_size_h: row.int_value("NoDeploySizeH")?,
        attack_push_back: row.int_value("AttackPushBack")?,
        ignore_pushback: row.bool("IgnorePushback")?,
        on_starting_action: starting_action_name(tables, row)?,
        on_death_action: hook(tables, row, "OnDeathAction")?,
        on_killed_action: hook(tables, row, "OnKilledAction")?,
        on_killed_done_action: hook(tables, row, "OnKilledDoneAction")?,
        death_damage: row.int_value("DeathDamage")?,
        death_damage_radius: row.int_value("DeathDamageRadius")?,
        death_push_back: row.int_value("DeathPushBack")?,
        death_spawn_character: (!death_spawn.is_empty()).then(|| death_spawn.clone()),
        // At least one for a row that spawns or launches on its death; any other row's count is
        // not loaded, whatever it sets (the evolved Skeleton Balloon's inherited one).
        death_spawn_count: if death_spawn.is_empty() && death_projectile.is_empty() {
            not_loaded(row, "DeathSpawnCount")
        } else {
            row.int_value("DeathSpawnCount")?.max(1)
        },
        death_spawn_character2: text(row, "DeathSpawnCharacter2")?,
        death_spawn_count2: row.int_value("DeathSpawnCount2")?,
        death_spawn_radius: row.int_value("DeathSpawnRadius")?,
        death_spawn_deploy_time_ms: row.int_value("DeathSpawnDeployTime")?,
        death_area_effect: text(row, "DeathAreaEffect")?,
        death_spawn_pushback: row.bool("DeathSpawnPushback")?,
        spawn_const_priority: row.bool("SpawnConstPriority")?,
        death_spawn_min_radius: row.int_value("DeathSpawnMinRadius")?,
        death_spawn_projectile: if death_projectile.is_empty() {
            None
        } else {
            Some(records.projectile(&death_projectile)?)
        },
        unmodelled_death_columns: unmodelled_death_columns(row, !death_spawn.is_empty())?,
        champion: champion(tables, row)?,
        ability: ability(tables, row)?,
        global_id: global_id(row)?,
        life_time_ms: row.int_value("LifeTime")?,
        target_only_buildings: row.bool("TargetOnlyBuildings")?,
        attack_sequence: attack_sequence(records, row)?,
        on_starting_attack_action: hook(tables, row, "OnStartingAttackAction")?,
        on_attack_action: hook(tables, row, "OnAttackAction")?,
        on_start_charging_action: hook(tables, row, "OnStartChargingAction")?,
        shield_lost_action: hook(tables, row, "ShieldLostAction")?,
        on_damage_taken_action: hook(tables, row, "OnDamageTakenAction")?,
        on_attack_self_action: hook(tables, row, "OnAttackSelfAction")?,
        on_hit_target_action: hook(tables, row, "OnHitTargetAction")?,
        on_after_dash_action: hook_17456(tables, row, "OnAfterDashAction")?,
        on_starting_dash_action: hook_17456(tables, row, "OnStartingDashAction")?,
        on_target_change_action: hook_17456(tables, row, "OnTargetChangeAction")?,
        on_deploy_pathfinding_stop_action: hook_17456(tables, row, "OnDeployPathfindingStopAction")?,
        damage_taken_cause_is_attacker: client_17_456::plays(tables.version())
            && !row.bool("OnDamageTakenActionInstigatorAsSelf")?,
        on_lifetime_expired_action: hook_17456(tables, row, "OnLifetimeExpiredAction")?,
        minimum_range: row.int_value("MinimumRange")?,
        sight_clip: sight_clip(row)?,
        sight_clip_side: row.int_value("SightClipSide")?,
        // libg Targeting_selectCandidate 0x12f6c04 reads it (+0x354); 16.635 data never fills it.
        sight_range_for_characters: if client_17_456::plays(tables.version()) {
            row.int_value("SightRangeForCharacters")?
        } else {
            0
        },
        load_first_hit: row.bool("LoadFirstHit")?,
        spawn_character: text(row, "SpawnCharacter")?,
        spawn_character2: text(row, "SpawnCharacter2")?,
        spawn_character3: text(row, "SpawnCharacter3")?,
        spawn_number: row.int_value("SpawnNumber")?,
        spawn_interval_ms: row.int_value("SpawnInterval")?,
        spawn_pause_time_ms: row.int_value("SpawnPauseTime")?,
        spawn_start_time_ms: row.int_value("SpawnStartTime")?,
        spawn_limit: row.int_value("SpawnLimit")?,
        destroy_at_limit: row.bool("DestroyAtLimit")?,
        spawn_character_with_deploy: row.bool("SpawnCharacterWithDeploy")?,
        untargetable_when_spawned: row.bool("UntargetableWhenSpawned")?,
        game_tags_to_set: tag_bits(tables, &row.string("GameTagsToSet")?)?,
        mana_collect_amount: row.int_value("ManaCollectAmount")?,
        mana_generate_time_ms: row.int_value("ManaGenerateTimeMs")?,
        mana_on_death_for_opponent: row.int_value("ManaOnDeathForOpponent")?,
        mana_on_death: row.int_value("ManaOnDeath")?,
        ignore_buffs: names_of(row, "IgnoreBuff")?,
        shield_hitpoints: row.int_value("ShieldHitpoints")?,
        stop_movement_after_ms: row.int_value("StopMovementAfterMS")?,
        wait_ms: row.int_value("WaitMS")?,
        death_inherit_ignore_list: row.bool("DeathInheritIgnoreList")?,
        spawn_attach: row.bool("SpawnAttach")?,
        spawn_max_angle: row.int_value("SpawnMaxAngle")?,
        spawn_attach_max_rotation: row.int_value("SpawnAttachMaxRotation")?,
        // Untracked reads: the census keeps both unmodelled.
        heal_on_morph: row.columns().get("HealOnMorph").and_then(|v| v.as_bool()).unwrap_or(false),
        morph_time_ms: row.columns().get("MorphTime").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
        charge_range: row.int_value("ChargeRange")?,
        charge_speed_multiplier: row.int_value("ChargeSpeedMultiplier")?,
        damage_special: row.int_value("DamageSpecial")?,
        keep_charging_after_attack: row.bool("KeepChargingAfterAttack")?,
        jump_enabled: row.bool("JumpEnabled")?,
        jump_height: row.int_value("JumpHeight")?,
        jump_speed: row.int_value("JumpSpeed")?,
        kamikaze: row.bool("Kamikaze")?,
        kamikaze_time_ms: row.int_value("KamikazeTime")?,
        multiple_targets: row.int_value("MultipleTargets")?,
        all_targets_hit: row.bool("AllTargetsHit")?,
        unique_multiple_targets: row.bool("UniqueMultipleTargets")?,
        remember_multiple_targets: row.bool("RememberMultipleTargets")?,
        buff_on_damage: named(row, "BuffOnDamage")?,
        buff_on_damage_time_ms: row.int_value("BuffOnDamageTime")?,
        group_max_size: row.int_value("GroupMaxSize")?,
        buff_after_hits: names_of(row, "BuffAfterHits")?,
        buff_after_hits_counts: ints_of(row, "BuffAfterHitsCount")?,
        buff_after_hits_times_ms: ints_of(row, "BuffAfterHitsTime")?,
        dash_cooldown: row.int_value("DashCooldown")?,
        dash_min_range: row.int_value("DashMinRange")?,
        dash_max_range: row.int_value("DashMaxRange")?,
        dash_damage: row.int_value("DashDamage")?,
        dash_radius: row.int_value("DashRadius")?,
        dash_push_back: row.int_value("DashPushBack")?,
        dash_landing_time_ms: row.int_value("DashLandingTime")?,
        dash_constant_time_ms: row.int_value("DashConstantTime")?,
        dash_immune_to_damage_time_ms: row.int_value("DashImmuneToDamageTime")?,
        dash_to_target_radius: row.bool("DashToTargetRadius")?,
        dash_count: row.int_value("DashCount")?,
        dash_secondary_range: row.int_value("DashSecondaryRange")?,
        back_dash_radius: row.int_value("BackDashRadius")?,
        target_only_troops: row.bool("TargetOnlyTroops")?,
        ignore_targets_with_buff: text(row, "IgnoreTargetsWithBuff")?,
        deprioritize_targets_with_buff: row.bool("DeprioritizeTargetsWithBuff")?,
        hovering: row.bool("Hovering")?,
        buff_when_not_attacking: named(row, "BuffWhenNotAttacking")?,
        buff_when_not_attacking_time_ms: row.int_value("BuffWhenNotAttackingTime")?,
        buff_when_not_attacking_use_attack_range: row.bool("BuffWhenNotAttackingUseAttackRange")?,
        start_with_buff_when_not_attacking: default_true(row, "StartWithBuffWhenNotAttacking")?,
        // Applied by the level setter's tail as the unit is made, for its own time.
        starting_buff: named(row, "StartingBuff")?,
        starting_buff_time_ms: row.int_value("StartingBuffTime")?,
        allow_area_damage_when_invisible: row.bool("AllowAreaDmgWhenInvisible")?,
        area_effect_on_hit: named(row, "AreaEffectOnHit")?,
        keep_target_with_pending_damage: default_true(row, "KeepTargetWithPendingDamage")?,
        hides_when_not_attacking: row.bool("HidesWhenNotAttacking")?,
        hide_time_ms: row.int_value("HideTimeMs")?,
        up_time_ms: row.int_value("UpTimeMs")?,
        on_appear_action: hook(tables, row, "OnAppearAction")?,
        on_disappear_action: hook(tables, row, "OnDisappearAction")?,
        ignore_clone: row.bool("IgnoreClone")?,
        ignore_resurrect: row.bool("IgnoreResurrect")?,
        // Read only by the entity's occlusion query, for the routing overlay.
        occluder: row.bool("IsOccluder")?,
        reflected_attack_buff: named(row, "ReflectedAttackBuff")?,
        reflected_attack_buff_duration_ms: row.int_value("ReflectedAttackBuffDuration")?,
        reflected_attack_radius: row.int_value("ReflectedAttackRadius")?,
        reflected_attack_damage: row.int_value("ReflectedAttackDamage")?,
        reflect_attack_crown_tower_damage: row.int_value("ReflectAttackCrownTowerDamage")?,
        cloned_version: named(row, "ClonedVersion")?,
        special_range: row.int_value("SpecialRange")?,
        special_min_range: row.int_value("SpecialMinRange")?,
        special_load_time_ms: row.int_value("SpecialLoadTime")?,
        projectile_special: if set(row, "ProjectileSpecial") {
            Some(records.projectile(&row.string("ProjectileSpecial")?)?)
        } else {
            None
        },
        special_ignore_buildings: row.bool("SpecialIgnoreBuildings")?,
        unmodelled_columns: with_charge_action(
            tables,
            with_attack_action(tables, unmodelled_columns(row)?, row)?,
            row,
        )?,
    };
    settle_unmodelled(tables, row, &mut data);
    Ok(data)
}
