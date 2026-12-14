//! The smoke observation of a standard battle and the per-tick stream payloads (the
//! smoke observer, draw log and event log). Keys are sorted at write time (`sink`).

use serde_json::{Value, json};

use crsim_core::battle::battle_entity::KIND_CHARACTER;
use crsim_core::battle::battle_random::Draw;
use crsim_core::battle::r#match::match_side::MatchSide;
use crsim_core::battle::unit::battle_world::Slot;
use crsim_core::battle::unit::standard1v1_battle::Standard1v1Battle;
use crsim_core::battle::unit::world_observer::{EventValue, WorldEvent};
use crsim_core::pathfinding::grid_entities::EntityRef;

/// `SmokeObserver.observe(battle, V1)`.
pub fn observe(standard: &Standard1v1Battle) -> Value {
    let world = &standard.world;
    let Some(ladder) = standard.ladder() else {
        panic!("the battle is not played as a match: no sides to observe");
    };
    let mut entities: Vec<Value> = world.holder.entities().iter().map(|&e| entity(standard, e)).collect();
    let referees = ladder.touchdown().map_or(&[][..], |t| t.referees());
    entities.extend(referees.iter().map(|r| json!({ "id": r.id, "side": 0, "x": r.x, "y": r.y })));
    let team_vs_team = ladder.is_team_vs_team();
    let sides: Vec<Value> =
        (0..ladder.player_count()).map(|s| side(ladder.side(s), s, !team_vs_team || s < 2)).collect();
    json!({
        "tick": standard.battle.tick(),
        "rng": world.random.state() as u32,
        "avatar_count": ladder.player_count(),
        "ended": ladder.is_ended(),
        "winner": ladder.winner(),
        "end_timer": ladder.end_timer_ms(),
        "entities": entities,
        "sides": sides,
    })
}

fn entity(standard: &Standard1v1Battle, handle: EntityRef) -> Value {
    let world = &standard.world;
    let slot = world.slot(handle);
    let base = slot.base();
    let (side, x, y) = match slot {
        Slot::Tower(_) | Slot::Character(_) => {
            let view = &world.we(handle).view;
            (view.side, view.x, view.y)
        }
        Slot::Projectile(p) => (p.side, p.x, p.y),
        Slot::AreaEffect(a) => (a.side, a.x, a.y),
        Slot::ActionOwner(_) => {
            panic!("no extraction for an entity of {}", slot.class_name())
        }
    };
    let mut item = json!({ "id": base.id(), "side": side, "x": x, "y": y });
    if base.kind() != KIND_CHARACTER {
        return item;
    }
    let Some(character) = world.as_we(handle) else {
        panic!("no extraction for a character of {}", slot.class_name());
    };
    let view = &character.view;
    let fields = item.as_object_mut().expect("an object");
    fields.insert("row".into(), json!(character.data.name));
    fields.insert("state".into(), json!(view.state));
    match &character.hit_points {
        None => {
            fields.insert("hp".into(), Value::Null);
            fields.insert("max_hp".into(), Value::Null);
            fields.insert("shield".into(), Value::Null);
        }
        Some(hp) => {
            fields.insert("hp".into(), json!(hp.hit_points));
            fields.insert("max_hp".into(), json!(hp.maximum));
            fields.insert("shield".into(), json!(hp.shield));
        }
    }
    item
}

/// Gotcha: a 2v2 observation lists all four players, but only sides 0 and 1 (the native view's two
/// logics) carry `hand` and `queue`; `with_hand` is false for sides 2, 3.
fn side(match_side: &MatchSide, side: i32, with_hand: bool) -> Value {
    let hand = &match_side.hand;
    if !with_hand {
        return json!({ "side": side, "elixir": match_side.elixir, "refill_ms": hand.cooldown_ms });
    }
    json!({
        "side": side,
        "elixir": match_side.elixir,
        "hand": hand.slots(),
        "queue": hand.queue(),
        "refill_ms": hand.cooldown_ms,
    })
}

/// DrawLog's `[range, result, caller]` per draw.
pub fn draws(drawn: &[Draw]) -> Value {
    Value::Array(drawn.iter().map(|d| json!([d.range, d.result, d.caller])).collect())
}

/// EventLog's `{"e":name,"a":[args]}` per event.
pub fn events(heard: &[WorldEvent]) -> Value {
    let list = heard
        .iter()
        .map(|e| json!({ "e": e.name, "a": e.args.iter().map(event_value).collect::<Vec<_>>() }))
        .collect();
    Value::Array(list)
}

fn event_value(value: &EventValue) -> Value {
    match value {
        EventValue::Null => Value::Null,
        EventValue::Bool(b) => json!(b),
        EventValue::Int(i) => json!(i),
        EventValue::Str(s) => json!(s),
        EventValue::Ref(id) => json!({ "ref": id }),
        EventValue::List(items) => Value::Array(items.iter().map(event_value).collect()),
        EventValue::Obj(fields) => {
            Value::Object(fields.iter().map(|(k, v)| ((*k).to_owned(), event_value(v))).collect())
        }
    }
}
