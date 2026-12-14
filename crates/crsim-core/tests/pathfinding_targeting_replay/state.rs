//! TargetingState in and out of the fixture's `state` / `stateAfter` objects, each field listed once.

use crsim_core::pathfinding::target::targeting_state::TargetingState;
use serde_json::{Map, Value, json};

use super::Ids;
use super::parse::{self, camel};

macro_rules! state_fields {
    (ints: [$($i:ident),*], bools: [$($b:ident),*], refs: [$($r:ident),*], lists: [$($l:ident),*]) => {
        fn read_fields(t: &mut TargetingState, v: &Value, ids: &mut Ids) {
            $(t.$i = parse::i(&v[camel(stringify!($i)).as_str()]);)*
            $(t.$b = parse::b(&v[camel(stringify!($b)).as_str()]);)*
            $(t.$r = crate::common::int(&v[camel(stringify!($r)).as_str()]).map(|id| ids.ref_of(id));)*
            $(t.$l = crate::pathfinding_fixture_replay::ints(&v[camel(stringify!($l)).as_str()]);)*
        }

        /// The recorded `stateAfter`: every field but owner, config, globals and the reference listener.
        pub fn after(t: &TargetingState, ids: &Ids) -> Value {
            let mut m = Map::new();
            $(m.insert(camel(stringify!($i)), json!(t.$i));)*
            $(m.insert(camel(stringify!($b)), json!(t.$b));)*
            $(m.insert(camel(stringify!($r)), ids.json(t.$r));)*
            $(m.insert(camel(stringify!($l)), json!(t.$l));)*
            Value::Object(m)
        }
    };
}

state_fields! {
    ints: [target_locking_buffs, last_reference_x, last_reference_y, last_reference_z,
        retarget_cooldown_ms, attack_sequence_index, attack_timer_ms, load_timer_ms,
        attack_block_timer_ms, resume_delay_elapsed_ms, resume_delay_ms, visit_hold_ms,
        target_lost_timer_ms, special_load_timer_ms, special_charge_timer_ms, dash_windup_ms,
        burst_progress_ms, burst_origin_x, burst_origin_y, burst_delay_timer_ms,
        attack_start_delay_ms, dash_chain_count, dash_first_x, dash_first_y,
        hit_bookkeeping_count, hit_bookkeeping_flag],
    bools: [targeting_component_active, movement_component_active, route_leads_away,
        kept_by_pending_damage_check, hit_started, charge_strike, instant_hit,
        attack_time_rounded_up, attack_resume_flag, hit_in_progress,
        hit_in_progress_without_reference, visit_suspended, special_load_pending,
        alive_check_bypass, skip_selection_next_visit],
    refs: [reference, previous_reference],
    lists: [hit_target_ids, remembered_target_ids]
}

/// `TargetingProbes.copy(state)`: every field, no reference listener.
pub fn read(v: &Value, ids: &mut Ids) -> TargetingState {
    let owner = ids.of(parse::i(&v["owner"]));
    let mut t = TargetingState::new(owner, parse::config(&v["config"]));
    t.globals = parse::globals(&v["globals"]);
    read_fields(&mut t, v, ids);
    t.has_reference_listener = false;
    let mut keys: Vec<String> = after(&t, ids)
        .as_object()
        .expect("after")
        .keys()
        .cloned()
        .collect();
    keys.extend(["owner", "config", "globals", "hasReferenceListener"].map(String::from));
    parse::expect_keys(v, &keys);
    t
}
