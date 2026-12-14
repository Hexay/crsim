//! Event arguments as the event log renders them (two levels deep): entities as refs, records and
//! beans as sorted objects whose nested engine objects shrink to their simple class name.
//! Split: values/unit_data.rs holds the UnitData record, values/records.rs the character and
//! action porters' beans.

mod action_getters;
mod records;
mod unit_data;

pub use records::{battle_action, goblin_hut_event, movement_state};
pub use unit_data::unit_data_record;

use crate::battle::action::action_holder;
use crate::battle::action::battle_action::Action;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::champion_controller::ChampionController;
use crate::battle::unit::buff_data::BuffData;
use crate::battle::unit::buff_instance::BuffInstance;
use crate::battle::unit::world_observer::EventValue;
use crate::pathfinding::combat::area_damage::{Area, Outcome};
use crate::pathfinding::combat::damage_result::DamageResult;
use crate::pathfinding::combat::rarity_table::RarityTable;
use crate::pathfinding::grid_entities::EntityRef;

pub fn r(id: i32) -> EventValue {
    EventValue::Ref(id)
}

pub fn or(id: Option<i32>) -> EventValue {
    id.map_or(EventValue::Null, EventValue::Ref)
}

pub fn i(value: i32) -> EventValue {
    EventValue::int(value)
}

pub fn l(value: i64) -> EventValue {
    EventValue::Int(value)
}

pub fn b(value: bool) -> EventValue {
    EventValue::Bool(value)
}

pub fn s(value: &str) -> EventValue {
    EventValue::Str(value.to_owned())
}

pub fn os(value: Option<&str>) -> EventValue {
    value.map_or(EventValue::Null, s)
}

pub fn oi(value: Option<i32>) -> EventValue {
    value.map_or(EventValue::Null, i)
}

pub fn refs(ids: &[i32]) -> EventValue {
    EventValue::List(ids.iter().copied().map(r).collect())
}

pub fn orefs(ids: Option<&[i32]>) -> EventValue {
    ids.map_or(EventValue::Null, refs)
}

pub fn ints(values: &[i32]) -> EventValue {
    EventValue::List(values.iter().copied().map(i).collect())
}

pub fn oints(values: Option<&[i32]>) -> EventValue {
    values.map_or(EventValue::Null, ints)
}

pub fn bools(values: &[bool]) -> EventValue {
    EventValue::List(values.iter().copied().map(b).collect())
}

pub fn strs(values: &[String]) -> EventValue {
    EventValue::List(values.iter().map(|v| s(v)).collect())
}

/// The 31-multiplier string hash over UTF-16 units; only for reproducing a hash set's order in a log.
fn string_hash31(value: &str) -> i32 {
    value.encode_utf16().fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(i32::from(c)))
}

/// A string hash set filled in this order, rendered in its iteration order: by bucket of the
/// final table, insertion order within a bucket.
/// Gotcha: a bucket past 8 entries would treeify and reorder; event sets stay far below that.
pub fn hash_set_order(inserted: &[String]) -> EventValue {
    let mut keys: Vec<&String> = Vec::new();
    for key in inserted {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    let mut capacity: usize = 16;
    while keys.len() > capacity * 3 / 4 {
        capacity *= 2;
    }
    let bucket = |key: &str| {
        let h = string_hash31(key);
        let spread = h ^ ((h as u32) >> 16) as i32;
        (spread as u32 as usize) & (capacity - 1)
    };
    keys.sort_by_key(|k| bucket(k));
    EventValue::List(keys.into_iter().map(|k| s(k)).collect())
}

pub fn damage_result(result: &DamageResult) -> EventValue {
    EventValue::obj(vec![
        ("landed", b(result.landed)),
        ("applied", i(result.applied)),
        ("died", b(result.died)),
        ("accepted", b(result.accepted)),
    ])
}

pub fn damage_area(area: &Area) -> EventValue {
    EventValue::obj(vec![
        ("x", i(area.x)),
        ("y", i(area.y)),
        ("radius", i(area.radius)),
        ("damage", i(area.damage)),
        ("towerDamage", i(area.tower_damage)),
        ("hitId", i(area.hit_id)),
        ("limit", i(area.limit)),
        ("ownSide", b(area.own_side)),
        ("hitsAir", b(area.hits_air)),
        ("hitsGround", b(area.hits_ground)),
        ("split", b(area.split)),
        ("push", i(area.push)),
        ("pushX", i(area.push_x)),
        ("pushY", i(area.push_y)),
    ])
}

fn view_refs(w: &BattleWorld, views: &[EntityRef]) -> EventValue {
    EventValue::List(views.iter().map(|&e| r(w.base_id(e))).collect())
}

fn entity(w: &BattleWorld, e: Option<EntityRef>) -> EventValue {
    or(e.map(|e| w.base_id(e)))
}

pub fn outcome(w: &BattleWorld, outcome: &Outcome) -> EventValue {
    EventValue::obj(vec![
        ("inCircle", view_refs(w, &outcome.in_circle)),
        ("validated", view_refs(w, &outcome.validated)),
        ("victims", view_refs(w, &outcome.victims)),
        ("damaged", view_refs(w, &outcome.damaged)),
        ("pushed", view_refs(w, &outcome.pushed)),
    ])
}

/// A RarityTable record at depth 1: every component is a primitive, a string or an `int[]`.
fn rarity_table(rarity: &RarityTable) -> EventValue {
    EventValue::obj(vec![
        ("levelCount", i(rarity.level_count)),
        ("name", s(rarity.name)),
        ("powerLevelMultiplier", ints(rarity.power_level_multiplier)),
        ("relativeLevel", i(rarity.relative_level)),
    ])
}

/// The record's components at depth 1 (it is always a direct event argument).
pub fn buff_data(buff: &BuffData) -> EventValue {
    let o = |v: &Option<String>| os(v.as_deref());
    EventValue::obj(vec![
        ("name", s(&buff.name)),
        ("rarity", rarity_table(&buff.rarity)),
        ("speedMultiplier", i(buff.speed_multiplier)),
        ("hitSpeedMultiplier", i(buff.hit_speed_multiplier)),
        ("damageMultiplier", i(buff.damage_multiplier)),
        ("spawnSpeedMultiplier", i(buff.spawn_speed_multiplier)),
        ("hitFrequency", i(buff.hit_frequency)),
        ("damagePerSecond", i(buff.damage_per_second)),
        ("crownTowerDamagePerHit", i(buff.crown_tower_damage_per_hit)),
        ("crownTowerDamagePercent", i(buff.crown_tower_damage_percent)),
        ("characterCrownTowerDamagePercent", i(buff.character_crown_tower_damage_percent)),
        ("buildingDamagePercent", i(buff.building_damage_percent)),
        ("hitTickFromSource", b(buff.hit_tick_from_source)),
        ("attractPercentage", i(buff.attract_percentage)),
        ("lateralPushPercentage", i(buff.lateral_push_percentage)),
        ("pushMassFactor", i(buff.push_mass_factor)),
        ("pushSpeedFactor", i(buff.push_speed_factor)),
        ("attractMinAngle", i(buff.attract_min_angle)),
        ("attractMaxAngle", i(buff.attract_max_angle)),
        ("controlledByParent", b(buff.controlled_by_parent)),
        ("enableStacking", b(buff.enable_stacking)),
        ("playerSpecificBuff", b(buff.player_specific_buff)),
        ("castIdSpecificBuff", b(buff.cast_id_specific_buff)),
        ("noEffectToCrownTowers", b(buff.no_effect_to_crown_towers)),
        ("ignoreBuildings", b(buff.ignore_buildings)),
        ("deathSpawn", o(&buff.death_spawn)),
        ("deathSpawnCount", i(buff.death_spawn_count)),
        ("deathSpawnRadius", i(buff.death_spawn_radius)),
        ("deathSpawnSameLocation", b(buff.death_spawn_same_location)),
        ("deathSpawnIsEnemy", b(buff.death_spawn_is_enemy)),
        ("deathSpawnDeployDelay", b(buff.death_spawn_deploy_delay)),
        ("otherBuffDeathSpawnAllowed", b(buff.other_buff_death_spawn_allowed)),
        ("invisible", b(buff.invisible)),
        ("notCloned", b(buff.not_cloned)),
        ("healPerSecond", i(buff.heal_per_second)),
        ("allowedOverHealPercent", i(buff.allowed_over_heal_percent)),
        ("lockTarget", b(buff.lock_target)),
        ("addAsIndividualBuff", b(buff.add_as_individual_buff)),
        ("aliveIfTrue", o(&buff.alive_if_true)),
        ("damageReduction", i(buff.damage_reduction)),
        ("ignorePushBack", b(buff.ignore_push_back)),
        ("cloneBuff", b(buff.clone_buff)),
        ("attachedInheritAs", o(&buff.attached_inherit_as)),
        ("gameTagsToSet", l(buff.game_tags_to_set)),
        ("overrideChargeRange", i(buff.override_charge_range)),
        ("overrideProjectile", o(&buff.override_projectile)),
        ("removeOnAttack", b(buff.remove_on_attack)),
        ("onStartAction", o(&buff.on_start_action)),
        ("onRemoveAction", o(&buff.on_remove_action)),
        ("onStackedAction", o(&buff.on_stacked_action)),
        ("spawnObject", o(&buff.spawn_object)),
        ("spawnStartTimeMs", i(buff.spawn_start_time_ms)),
        ("spawnIntervalMs", i(buff.spawn_interval_ms)),
        ("spawnLimit", i(buff.spawn_limit)),
        ("spawnNumber", i(buff.spawn_number)),
        ("spawnPauseTimeMs", i(buff.spawn_pause_time_ms)),
        ("spawnerAliveRequired", b(buff.spawner_alive_required)),
        ("unmodelledColumns", strs(&buff.unmodelled_columns)),
    ])
}

/// Every field but the buff row, which the renderer skips. The same at depth 1 and 2: every field
/// is a primitive, a string or an entity.
pub fn buff_instance(w: &BattleWorld, buff: &BuffInstance) -> EventValue {
    EventValue::obj(vec![
        ("key", s(&buff.key)),
        ("remaining", i(buff.remaining)),
        ("total", i(buff.total)),
        ("hitCounter", i(buff.hit_counter)),
        ("packedLevel", i(buff.packed_level)),
        ("source", entity(w, buff.source)),
        ("side", i(buff.side)),
        ("castId", i(buff.cast_id)),
        ("sourceLauncherId", i(buff.source_launcher_id)),
        ("parent", entity(w, buff.parent)),
        ("spawnTimer", i(buff.spawn_timer)),
        ("spawnWaveMade", i(buff.spawn_wave_made)),
        ("spawnsLeft", i(buff.spawns_left)),
    ])
}

pub fn buff_instances(w: &BattleWorld, buffs: &[BuffInstance]) -> EventValue {
    EventValue::List(buffs.iter().map(|x| buff_instance(w, x)).collect())
}

/// A ChampionController rendered at depth 2: its own fields and its ActionInstance's
/// (`action`, a ChampionAbility object one level down; `tags`, `finished`, read
/// from the instance in its king's holder).
pub fn champion_controller(w: &BattleWorld, slot: &ChampionController) -> EventValue {
    let serial = w.tower(slot.king).champion_slots[(slot.slot - 1) as usize].expect("a made champion slot");
    let instance = action_holder::holder(w, slot.king)
        .and_then(|h| h.instance(serial))
        .expect("a listed champion slot");
    let tree = w.tree(slot.row.tree);
    let Action::ChampionAbility(ability) = tree.get(slot.row.id) else {
        panic!("champion slot {} runs no ChampionAbility", slot.slot);
    };
    EventValue::obj(vec![
        (
            "action",
            EventValue::obj(vec![
                ("allowDynamicReassignments", b(ability.allow_dynamic_reassignments)),
                ("row", s("ActionRow")),
            ]),
        ),
        ("champion", slot.champion.as_deref().map_or(EventValue::Null, unit_data_record)),
        ("charges", i(slot.charges)),
        ("cooldownFullMs", i(slot.cooldown_full_ms)),
        ("cooldownMs", i(slot.cooldown_ms)),
        ("deckIndex", i(slot.deck_index)),
        ("deployIndex", i(slot.deploy_index)),
        ("finished", b(instance.finished)),
        ("override", i(slot.r#override)),
        ("paidMana", i(slot.paid_mana)),
        ("slot", i(slot.slot)),
        ("state", i(slot.state)),
        ("tags", l(instance.tags)),
        ("triggerMs", i(slot.trigger_ms)),
    ])
}
