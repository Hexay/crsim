//! Beans and records the character and action porters render: a MovementState and a
//! GoblinHutLifeState.Event.

use super::{EventValue, b, i, ints, l, s, strs};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::{Action, ActionTree};
use crate::battle::action::functions::IntSupplier;
use crate::battle::action::goblin_hut_life_state::{GoblinHutLifeStateEvent, Memory};
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::r#move::movement_state::MovementState;

/// The class name of an action: its `Action` variant's name.
pub(super) fn class_name(action: &Action) -> String {
    let debug = format!("{action:?}");
    debug.split(['(', ' ', '{']).next().unwrap_or_default().to_owned()
}

/// A closure supplier at depth 0 (every IntSupplier the bindings make is one).
pub(super) fn supplier(gate: &Option<IntSupplier>) -> EventValue {
    gate.as_ref().map_or(EventValue::Null, |_| s("<fn>"))
}

/// A row action rendered at depth 2: its own fields plus `{row: ActionRow}`, the row's fields at
/// depth 0 (`nextAction` as its class name, suppliers as `<fn>`).
pub fn battle_action(w: &BattleWorld, action: ActionRef) -> EventValue {
    let tree = w.tree(action.tree);
    let node = tree.get(action.id);
    let class = class_name(node);
    let Some(row) = node.row() else {
        crate::refuse!("rendering the {class} action as an event argument is not modelled");
    };
    let next = row.next_action.map_or(EventValue::Null, |id| s(&next_class(&tree, id)));
    let mut fields = super::action_getters::own_getters(super::action_getters::G { tree: &tree, d: 1 }, node);
    fields.push((
        "row",
        EventValue::obj(vec![
            ("abortIfInstigatorDies", b(row.abort_if_instigator_dies)),
            ("delayMs", i(row.delay_ms)),
            ("executeIf", supplier(&row.execute_if)),
            ("forceStopIf", supplier(&row.force_stop_if)),
            ("name", s(&row.name)),
            ("nextAction", next),
            ("nextActionWait", b(row.next_action_wait)),
            ("pausedIf", supplier(&row.paused_if)),
            ("phase", i(row.phase)),
            ("singleton", b(row.singleton)),
            ("tags", l(row.tags)),
        ]),
    ));
    EventValue::obj(fields)
}

fn next_class(tree: &ActionTree, id: crate::battle::action::battle_action::ActionId) -> String {
    super::action_getters::log_name(&class_name(tree.get(id)))
}

/// pushbackRequested's MovementState (every field; the route one level down shows only `empty`).
pub fn movement_state(m: &MovementState) -> EventValue {
    EventValue::obj(vec![
        ("targetX", i(m.target_x)),
        ("targetY", i(m.target_y)),
        ("pushbackBudget", i(m.pushback_budget)),
        ("blockCountdown", i(m.block_countdown)),
        ("pushbackInFlight", i(m.pushback_in_flight)),
        ("attackPushback", i(m.attack_pushback)),
        ("explicitX", i(m.explicit_x)),
        ("explicitY", i(m.explicit_y)),
        ("route", EventValue::obj(vec![("empty", b(m.route.is_empty()))])),
        ("routeLeadsAway", i(m.route_leads_away)),
        ("chargeProgress", i(m.charge_progress)),
        ("moveTimeMs", i(m.move_time_ms)),
        ("moveTimeMsCopy", i(m.move_time_ms_copy)),
        ("avoidanceBlend", i(m.avoidance_blend)),
        ("dashStopsInRange", i(m.dash_stops_in_range)),
        ("waypointReached", i(m.waypoint_reached)),
        ("jumpTotalDistance", i(m.jump_total_distance)),
        ("dashTimeMs", i(m.dash_time_ms)),
        ("jumpHeights", ints(&m.jump_heights)),
        ("jumpAbsoluteHeights", ints(&m.jump_absolute_heights)),
        ("pushX", i(m.push_x)),
        ("pushY", i(m.push_y)),
        ("pushCount", i(m.push_count)),
        ("workVector", ints(&m.work_vector)),
        ("pushStuck", i(m.push_stuck)),
        ("pushUnclamped", i(m.push_unclamped)),
        ("routeDirX", i(m.route_dir_x)),
        ("routeDirY", i(m.route_dir_y)),
    ])
}

fn memory(m: &Memory) -> EventValue {
    EventValue::obj(vec![
        ("timerMs", i(m.timer_ms)),
        ("target", i(m.target)),
        ("lost", b(m.lost)),
        ("count", i(m.count)),
    ])
}

/// A `GoblinHutLifeStateEvent` (its fields; `Memory` one level down, all primitives).
pub fn goblin_hut_event(event: &GoblinHutLifeStateEvent) -> EventValue {
    use GoblinHutLifeStateEvent as E;
    match event {
        E::Stepped { start, before, calls, after } => EventValue::obj(vec![
            ("start", b(*start)),
            ("before", before.as_ref().map_or(EventValue::Null, memory)),
            ("calls", strs(calls)),
            ("after", memory(after)),
        ]),
        E::Found { listed, found } => EventValue::obj(vec![("listed", ints(listed)), ("found", i(*found))]),
        E::SpawnPoint { count, index, target, x, y, at_x, at_y } => EventValue::obj(vec![
            ("count", i(*count)),
            ("index", i(*index)),
            ("target", i(*target)),
            ("x", i(*x)),
            ("y", i(*y)),
            ("atX", i(*at_x)),
            ("atY", i(*at_y)),
        ]),
        E::TargetLeft { target } => EventValue::obj(vec![("target", i(*target))]),
    }
}
