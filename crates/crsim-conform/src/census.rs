//! The build-or-refuse census: one line per table row the records read and per action row, each
//! records call's outcome `{"ok": value}` or `{"e": "ErrorKind: message"}`.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use crsim_core::battle::action::battle_action::{Action, ActionTree, InTree};
use crsim_core::battle::action::functions::{BoundExpression, IntSupplier, IntUnaryOperator, LongSupplier};
use crsim_core::battle::data::action_binding::ActionBinding;
use crsim_core::battle::data::action_rows::ActionRows;
use crsim_core::battle::data::battle_records::BattleRecords;
use crsim_core::battle::data::failure::{Built, Failure};
use crsim_tables::battle::data::game_tables::GameTables;
use serde::Serialize;
use serde_json::{Map, Value, json};

pub const CARD_TABLES: [&str; 6] = [
    "spells_characters",
    "spells_buildings",
    "spells_other",
    "spells_evolved",
    "spells_hero_form",
    "support_cards",
];
const DECK_TABLES: [&str; 3] = ["spells_characters", "spells_buildings", "spells_other"];

/// The census's binding: expressions as text, variable keys as BattleWorld declares them.
pub struct CensusBinding<'a> {
    pub tables: &'a GameTables,
}

impl ActionBinding for CensusBinding<'_> {
    fn expression(&self, text: &str) -> Built<IntSupplier> {
        Ok(IntSupplier::Expr(BoundExpression::text_only(text)))
    }

    fn variable_key(&self, name: &str) -> Built<i32> {
        let variables = self.tables.table("variables")?;
        if variables.has(name) {
            return Ok(variables.row(name)?.index());
        }
        Err(Failure::argument(format!("the battle declares no variable {name}")))
    }

    fn tags(&self) -> LongSupplier {
        LongSupplier::OwnerTags(None)
    }

    fn spawn_rate(&self) -> IntSupplier {
        IntSupplier::SpawnRate(None)
    }

    fn hit_speed(&self) -> IntUnaryOperator {
        IntUnaryOperator::HitSpeed(None)
    }
}

/// Every object's keys in byte order, recursively.
pub fn sorted(v: Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut entries: Vec<(String, Value)> = m.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(entries.into_iter().map(|(k, v)| (k, sorted(v))).collect())
        }
        Value::Array(a) => Value::Array(a.into_iter().map(sorted).collect()),
        other => other,
    }
}

fn to_value<T: Serialize + ?Sized>(x: &T) -> Value {
    sorted(serde_json::to_value(x).expect("census value serializes"))
}

/// Replaces each `{"$node": n}` placeholder with the action, CensusJson's "$id"/"$ref" form.
struct Expander<'a> {
    tree: &'a ActionTree,
    seen: HashMap<u32, usize>,
}

impl Expander<'_> {
    fn expand(&mut self, v: Value) -> Value {
        match v {
            Value::Object(m) => {
                if m.len() == 1 && let Some(n) = m.get("$node").and_then(Value::as_u64) {
                    return self.node(n as u32);
                }
                Value::Object(m.into_iter().map(|(k, v)| (k, self.expand(v))).collect())
            }
            Value::Array(a) => Value::Array(a.into_iter().map(|v| self.expand(v)).collect()),
            other => other,
        }
    }

    fn node(&mut self, n: u32) -> Value {
        let action = self.tree.get(crsim_core::battle::action::battle_action::ActionId(n));
        if let Action::CycleReference(_) = action {
            return to_value(action);
        }
        if let Some(id) = self.seen.get(&n) {
            return json!({ "$ref": id });
        }
        let id = self.seen.len();
        self.seen.insert(n, id);
        let Value::Object(mut m) = to_value(action) else {
            panic!("an action serializes as an object")
        };
        m.insert("$id".into(), json!(id));
        sorted(self.expand(Value::Object(m)))
    }
}

pub fn in_tree<T: Serialize>(built: &InTree<T>) -> Value {
    Expander { tree: &built.tree, seen: HashMap::new() }.expand(to_value(&built.value))
}

/// A call's outcome; a panic (an unported path) is reported, not propagated.
fn outcome<T>(call: impl FnOnce() -> Built<T>, value: impl FnOnce(&T) -> Value) -> Value {
    match catch_unwind(AssertUnwindSafe(call)) {
        Ok(Ok(t)) => json!({ "ok": value(&t) }),
        Ok(Err(e)) => json!({ "e": e.to_string() }),
        Err(p) => {
            let text = p
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| p.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                .unwrap_or_default();
            json!({ "e": format!("panic: {text}") })
        }
    }
}

fn plain<T: Serialize>(t: &T) -> Value {
    to_value(t)
}

fn line(kind: &str, name: &str) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("kind".into(), json!(kind));
    m.insert("name".into(), json!(name));
    m
}

/// The census lines, keys sorted and no spaces, as Census.write writes them.
pub fn lines(tables: Arc<GameTables>) -> Vec<String> {
    let records = Arc::new(BattleRecords::new(Arc::clone(&tables)));
    let actions = ActionRows::new(Arc::clone(&tables), Arc::clone(&records));
    let binding = CensusBinding { tables: &tables };
    let r = &records;
    let mut out: Vec<Map<String, Value>> = Vec::new();
    let rows = |table: &str| -> Vec<String> {
        tables.table(table).expect("table").rows().map(|r| r.name().to_owned()).collect()
    };
    let each = |out: &mut Vec<Map<String, Value>>, table: &str, kind: &str, fill: &dyn Fn(&mut Map<String, Value>, &str)| {
        for name in rows(table) {
            let mut l = line(kind, &name);
            fill(&mut l, &name);
            out.push(l);
        }
    };
    for table in ["characters", "buildings"] {
        each(&mut out, table, "unit", &|l, n| {
            l.insert("unit".into(), outcome(|| r.unit(n), |u| plain(&**u)));
        });
    }
    each(&mut out, "projectiles", "projectile", &|l, n| {
        l.insert("projectile".into(), outcome(|| r.projectile(n), |p| plain(&**p)));
    });
    each(&mut out, "area_effect_objects", "areaEffect", &|l, n| {
        l.insert("areaEffect".into(), outcome(|| r.area_effect(n), |a| plain(&**a)));
    });
    each(&mut out, "character_buffs", "buff", &|l, n| {
        l.insert("buff".into(), outcome(|| r.buff(n), |b| plain(&**b)));
    });
    for name in tables.inline_buff_names() {
        let mut l = line("buff", &name);
        l.insert("inline".into(), json!(true));
        l.insert("buff".into(), outcome(|| r.buff(&name), |b| plain(&**b)));
        out.push(l);
    }
    each(&mut out, "game_object_filters", "filter", &|l, n| {
        l.insert("filter".into(), outcome(|| r.filter(n), |f| plain(&**f)));
    });
    each(&mut out, "shapes", "shape", &|l, n| {
        l.insert("circleRadius".into(), outcome(|| r.circle_radius(n), plain));
        l.insert("circleChecksOrigin".into(), outcome(|| r.circle_checks_origin(n), plain));
    });
    let mut pool = std::collections::HashSet::new();
    for table in DECK_TABLES {
        for row in tables.table(table).expect("table").rows() {
            if !row.bool("NotInUse").expect("bool") && !row.bool("NotVisible").expect("bool") {
                pool.insert(row.name().to_owned());
            }
        }
    }
    for table in CARD_TABLES {
        each(&mut out, table, "card", &|l, n| {
            l.insert("table".into(), json!(table));
            l.insert("ladderPool".into(), json!(pool.contains(n)));
            l.insert("card".into(), outcome(|| r.card(n), |c| plain(&**c)));
            l.insert("matchCard".into(), outcome(|| r.match_card(n), |c| plain(&**c)));
            l.insert("cardChampion".into(), outcome(|| r.card_champion(n), plain));
            l.insert("troopCard".into(), outcome(|| r.troop_card(n), plain));
            l.insert("spellCard".into(), outcome(|| r.spell_card(n), plain));
            l.insert("spellOrBuildingCard".into(), outcome(|| r.spell_or_building_card(n), plain));
        });
    }
    each(&mut out, "card_groups", "cardGroup", &|l, n| {
        l.insert("cardGroup".into(), outcome(|| r.card_group(n), plain));
        l.insert("cardGroupHeroes".into(), outcome(|| r.card_group_heroes(n), plain));
    });
    each(&mut out, "game_modes", "gameMode", &|l, n| {
        l.insert("timeline".into(), outcome(|| r.game_mode_timeline(n), plain));
        l.insert("startCooldownMs".into(), outcome(|| r.battle_start_cooldown_ms(n), plain));
    });
    each(&mut out, "globals", "global", &|l, n| {
        l.insert("number".into(), outcome(|| r.global_number(n), plain));
        l.insert("boolean".into(), outcome(|| r.global_boolean(n), plain));
        l.insert("text".into(), outcome(|| r.global_text(n), plain));
    });
    each(&mut out, "damage_types", "damageType", &|l, n| {
        l.insert(
            "damageType".into(),
            outcome(|| actions.damage_type(Some(n), &binding), |d| match d {
                Some(d) => in_tree(d),
                None => Value::Null,
            }),
        );
    });
    for name in tables.action_names() {
        let mut l = line("action", &name);
        l.insert("build".into(), outcome(|| actions.build(&name, &binding), in_tree));
        l.insert("playsEffect".into(), outcome(|| actions.plays_effect(&name), plain));
        out.push(l);
    }
    let mut l = line("endScreenDelay", "");
    l.insert("endScreenDelayMs".into(), outcome(|| r.end_screen_delay_ms(), plain));
    out.push(l);
    out.into_iter()
        .map(|m| serde_json::to_string(&sorted(Value::Object(m))).expect("line"))
        .collect()
}
