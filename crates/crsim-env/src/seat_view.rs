//! What a seat's screen shows of the world: which entities it draws, which as a tunnelling trail,
//! and whose health bar.

use std::sync::Arc;

// Every map here is looked up, never iterated, so a fast hasher is safe.
use rustc_hash::{FxHashMap, FxHashSet};

use crsim_core::battle::unit::battle_world::BattleWorld;
use crsim_core::battle::unit::character_entity as hiding;
use crsim_core::pathfinding::grid_entities::EntityRef;
use crsim_core::pathfinding::grid_entity_state;
use crsim_tables::battle::data::game_tables::GameTables;

/// A trail row names no card: the screen shows a tunnel's dirt, not the card under it.
pub const TRAIL_NAMES_CARD: bool = false;

pub fn sees(w: &BattleWorld, seat: i32, e: EntityRef) -> bool {
    let world = w.we(e);
    if world.side() == seat {
        return true;
    }
    match w.as_ch(e) {
        Some(c) => c.entity.view.state != grid_entity_state::WAITING_TO_DEPLOY,
        None => true,
    }
}

pub fn trail(w: &BattleWorld, seat: i32, e: EntityRef) -> bool {
    w.we(e).side() != seat
        && w.as_ch(e).is_some()
        && hiding::underground(w, e)
        && w.ch(e).entity.data.flying_height == 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rule {
    None,
    Always,
    Damaged,
}

/// The tables' health bar rules, shared by every env of the tables.
#[derive(Debug, Default)]
pub struct BarRules {
    rules: FxHashMap<String, Rule>,
    hide_while_running: FxHashSet<String>,
}

impl BarRules {
    pub fn new(tables: &GameTables) -> Self {
        let mut rules = FxHashMap::default();
        let names = tables.table_names();
        for table in ["buildings", "characters"] {
            if !names.iter().any(|n| n == table) {
                continue;
            }
            for row in tables.table(table).expect("a listed table").rows() {
                let hide = row.bool("HideHealthbar").unwrap_or_else(|r| panic!("{r}"));
                let rule = if !hide {
                    Rule::Always
                } else if builds_health_bar(row.value("OnStartingClientActions")) {
                    Rule::Damaged
                } else {
                    Rule::None
                };
                rules.insert(row.name().to_owned(), rule);
            }
        }
        let mut hide_while_running = FxHashSet::default();
        for name in tables.action_names() {
            let action = tables.action(&name).expect("a listed action");
            if action.fields().path("HideHealthbarWhileRolling").as_boolean_or(false) {
                hide_while_running.insert(name);
            }
        }
        BarRules { rules, hide_while_running }
    }

    fn rule(&self, name: &str) -> Rule {
        self.rules.get(name).copied().unwrap_or(Rule::Always)
    }
}

fn builds_health_bar(actions: Option<crsim_tables::jnode::JNode<'_>>) -> bool {
    let Some(actions) = actions else { return false };
    if actions.is_null() || actions.is_missing_node() {
        return false;
    }
    let names: Vec<_> = if actions.is_array() { actions.elements().collect() } else { vec![actions] };
    names.into_iter().any(|n| n.as_text().to_lowercase().contains("healthbar"))
}

/// The health bars the screen draws, and the units damaged since they came.
#[derive(Clone, Debug)]
pub struct Bars {
    rules: Arc<BarRules>,
    damaged: FxHashSet<i32>,
    shields: FxHashMap<i32, i32>,
}

impl Bars {
    pub fn new(rules: Arc<BarRules>) -> Self {
        Bars { rules, damaged: FxHashSet::default(), shields: FxHashMap::default() }
    }

    pub fn clear(&mut self) {
        self.damaged.clear();
        self.shields.clear();
    }

    pub fn watch(&mut self, w: &BattleWorld) {
        for &e in w.holder.entities() {
            let Some(c) = w.as_ch(e) else { continue };
            if self.rules.rule(&c.entity.data.name) != Rule::Damaged {
                continue;
            }
            let id = w.base_id(e);
            let Some(points) = &c.entity.hit_points else { continue };
            if self.damaged.contains(&id) {
                continue;
            }
            let mut shield_changed = false;
            match self.shields.get(&id) {
                None => {
                    self.shields.insert(id, points.shield);
                }
                Some(&last) if points.shield_maximum >= 1 && last != points.shield => {
                    shield_changed = true;
                    self.shields.insert(id, points.shield);
                }
                Some(_) => {}
            }
            if shield_changed || points.hit_points != points.maximum {
                self.damaged.insert(id);
            }
        }
    }

    pub fn shown(&self, w: &BattleWorld, seat: i32, e: EntityRef) -> bool {
        if w.we(e).side() == seat {
            return true;
        }
        let Some(c) = w.as_ch(e) else { return true };
        if hiding::underground(w, e) {
            return false;
        }
        match self.rules.rule(&c.entity.data.name) {
            Rule::Damaged => self.damaged.contains(&w.base_id(e)) && !self.rolling(w, e),
            rule => rule == Rule::Always,
        }
    }

    fn rolling(&self, w: &BattleWorld, e: EntityRef) -> bool {
        if self.rules.hide_while_running.is_empty() {
            return false;
        }
        let Some(holder) = &w.we(e).action_holder else { return false };
        holder.running.iter().any(|instance| {
            !instance.finished && {
                let tree = w.tree(instance.action.tree);
                self.rules.hide_while_running.contains(tree.get(instance.action.id).name())
            }
        })
    }
}
