//! JSON → pathfinding structs for targeting.jsonl.zst. Keys are the camelCase of the Rust
//! field; `from_json!` also requires the object to hold exactly those keys.

use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::target::attack_sequence_entry::AttackSequenceEntry;
use crsim_core::pathfinding::target::default_selection_queries::DefaultSelectionQueries;
use crsim_core::pathfinding::target::default_target_selection::Rules;
use crsim_core::pathfinding::target::target_view::{Acceptance, TargetView};
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_globals::TargetingGlobals;
use serde_json::Value;
use std::sync::Arc;

use super::Ids;

pub fn camel(snake: &str) -> String {
    let mut out = String::with_capacity(snake.len());
    let mut upper = false;
    for c in snake.chars() {
        if c == '_' {
            upper = true;
        } else if upper {
            out.push(c.to_ascii_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// Panics unless the object's keys are exactly `keys` (so no recorded field goes unread).
pub fn expect_keys(v: &Value, keys: &[String]) {
    let obj = v.as_object().unwrap_or_else(|| panic!("object, got {v}"));
    let mut have: Vec<&str> = obj.keys().map(String::as_str).collect();
    let mut want: Vec<&str> = keys.iter().map(String::as_str).collect();
    have.sort();
    want.sort();
    assert_eq!(have, want, "fixture keys vs modelled fields");
}

macro_rules! key {
    ($f:ident) => {
        $crate::pathfinding_targeting_replay::parse::camel(stringify!($f))
    };
    ($f:ident, $k:literal) => {
        $k.to_string()
    };
}

/// `from_json!(v => T { field: reader, field["jsonKey"]: reader, .. })`.
macro_rules! from_json {
    ($v:expr => $ty:ident { $($f:ident $([$k:literal])?: $kind:expr),* $(,)? } $(, ..$rest:expr)?) => {{
        let v: &serde_json::Value = $v;
        $crate::pathfinding_targeting_replay::parse::expect_keys(v, &[$(key!($f $(, $k)?)),*]);
        $ty { $($f: $kind(&v[key!($f $(, $k)?).as_str()]),)* $(..$rest)? }
    }};
}

pub fn i(v: &Value) -> i32 {
    crate::common::int(v).unwrap_or_else(|| panic!("int, got {v}"))
}

pub fn l(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("long, got {v}"))
}

pub fn b(v: &Value) -> bool {
    v.as_bool().unwrap_or_else(|| panic!("bool, got {v}"))
}

pub fn s(v: &Value) -> Option<String> {
    (!v.is_null()).then(|| v.as_str().unwrap_or_else(|| panic!("string, got {v}")).to_string())
}

pub fn name(v: &Value) -> String {
    s(v).expect("name")
}

fn ints(v: &Value) -> Option<Arc<[i32]>> {
    crate::pathfinding_fixture_replay::id_list(v).map(Into::into)
}

fn entry(v: &Value) -> AttackSequenceEntry {
    from_json!(v => AttackSequenceEntry {
        range_override: i, minimum_range_override: i, sight_range_override: i,
        hit_speed_multiplier: i, multiple_targets_override: i, remember_multiple_targets: i,
        attack_start_delay: i,
    })
}

fn entries(v: &Value) -> Option<Arc<[AttackSequenceEntry]>> {
    (!v.is_null()).then(|| v.as_array().expect("entries").iter().map(entry).collect())
}

pub fn config(v: &Value) -> TargetingConfig {
    from_json!(v => TargetingConfig {
        config_key: |v: &Value| s(v).map(Into::into), range: i, minimum_range: i, special_range: i, collision_radius: i,
        sight_range: i, sight_range_for_characters: i, sight_clip: i, sight_clip_side: i,
        attack_sequence_mode: i, attack_sequence_length: i, attack_sequence_step_ids: ints,
        attack_sequence_step_before_start: i, attack_sequence_entries: entries,
        target_lowest_hp: b, is_building: b, is_summoner_tower: b, building_target: b,
        target_only_buildings: b, target_only_troops: b, target_only_towers: b,
        target_only_king_tower: b, do_not_target_towers: b, attacks_ground: b, attacks_air: b,
        suck_elixir_speed: i, dash_count: i, ignore_targets_with_buff: b,
        deprioritize_targets_with_buff: b, morph_keep_target: b, life_time: i,
        has_projectile: b, has_special_projectile: b, hit_speed: i, load_time: i,
        load_first_hit: b, load_after_retarget: b, reset_hit_timer_when_no_target: b,
        reselects_every_visit: b, drops_reference_after_attack: b, dash_cooldown: i,
        dash_min_range: i, dash_max_range: i, dash_distance: i, dash_landing_time: i,
        dashing_pushback: i, dash_stops_at_contact: b, has_dash_start_effect: b,
        special_min_range: i, special_load_time: i, special_charge_time: i,
        special_ignore_buildings: b, special_attacks_to_ignore_list: b, burst: i,
        burst_delay: i, burst_keep_target: b, multiple_targets: i, unique_multiple_targets: b,
        all_targets_hit: b, remember_multiple_targets: b, attack_dash_time: i,
        attack_finish_time: i, override_attack_finish_time: b,
        keep_target_with_pending_damage: b, jump_height: i, has_on_starting_attack_action: b,
        has_hit_effect: b, hit_effect_variant: i, burst_affect_animation: b,
        stop_time_after_attack: i, crown_tower_damage_percent: i, area_damage_radius: i,
        self_as_aoe_center: b, keep_charging_after_attack: b, dash_immune_to_damage_time: i,
    })
}

pub fn globals(v: &Value) -> TargetingGlobals {
    from_json!(v => TargetingGlobals {
        range_extension_to_keep_target: i, attack_finish_time_ms: i,
        preserve_target_if_hit_started: b, current_target_ignores_pending_damage: b,
        compare_using_hit_started: b, clear_special_load_on_reference_loss: b,
        load_first_hit_reset_timer_when_zapped: b, load_first_hit_reset_timer_after_attack: b,
        load_first_hit_keep_loaded_after_discard: b, pending_damage_ignore_if_duration_less: i,
        cancel_hit_from_long_distance: b, cancel_hit_from_long_distance_range: i,
    })
}

pub fn rules(v: &Value) -> Rules {
    from_json!(v => Rules {
        disable_path_lane_id: b, princess_towers_always_default: b,
        x_position_based_tower_targeting: b, use_lane_id: b,
    })
}

/// Every field but `flag_bits` (shared by the sample, set by the caller).
pub fn grid_entity(v: &Value) -> GridEntity {
    from_json!(v => GridEntity {
        id: i, name: name, side: i, entity_type["type"]: i, lane: i, x: i, y: i, z: i,
        height_offset: i, dir_x: i, dir_y: i, prev_x: i, prev_y: i, prev_z: i, state: i,
        flags: l, pending_flags: l, collision_radius: i, mass: i, crown_tower: b, building: b,
        beside_building_query["hasBesideBuildingQuery"]: b, air: b, occludes: b, occluder: b,
        moved_since_copy: b, alive: b, deploy_countdown: i, delay: i, movement_active: b,
        movement_component: b, attached: b, clone: b, block_countdown_ms: i,
        king_candidate: i, targetable: i, squared_distance_reduction: i,
        pending_damage_amount: i, pending_damage_duration_ms: i,
    }, ..GridEntity::default())
}

/// The recorder wraps every view's acceptance, so each one answers through the host.
pub fn view(v: &Value, ids: &Ids) -> TargetView {
    let entity = ids.of(i(&v["entity"]));
    let config = |c: &Value| (!c.is_null()).then(|| config(c));
    from_json!(v => TargetView {
        entity: |_: &Value| entity, config: config, hit_points: i, hit_points_present: b,
        buff_component_present: b, pending_damage_key: i, hidden_countdown_ms: i,
        crown_tower_target: b, summoner_tower_entity: b,
    }, ..TargetView { acceptance: Acceptance::Host, ..TargetView::new(entity, None) })
}

pub fn default_selection_queries(v: &Value, ids: &mut Ids) -> DefaultSelectionQueries {
    let special: Vec<_> = crate::pathfinding_fixture_replay::ints(&v["specialObjects"])
        .into_iter()
        .map(|id| ids.ref_of(id))
        .collect();
    let seed = crate::common::int(&v["alternateSeed"]).map(|id| ids.ref_of(id));
    from_json!(v => DefaultSelectionQueries {
        alternate_seed_active: b, alternate_seed: |_: &Value| seed, suppress_tower_seed: b,
        alternate_goal_mode: b, special_objects_active: b,
        special_objects: |_: &Value| special.clone(), registered_object_count: i,
        plugin_override: b, unit_side: i, excluded_config_key: |v: &Value| s(v).map(Into::into),
    })
}
