//! The battle's actions built from the game's action rows, for one entity. Split: the
//! column sets in `reads.rs`/`reads_more.rs`, the static field readers in `fields.rs`, one tree's
//! Build in `build.rs`, the class switch in `dispatch.rs`, and the class builders by helper
//! (`simple*.rs` the switch's inline cases, the rest named after their helpers).

mod build;
mod dispatch;
mod fields;
mod helpers_a;
mod helpers_b;
mod reads;
mod reads_more;
mod switch_cases;
mod switch_cases_more;

use std::sync::Arc;

use crsim_tables::battle::data::game_tables::GameTables;
use serde_json::Value;

use super::action_binding::ActionBinding;
use super::battle_records::BattleRecords;
use super::failure::{Built, Failure};
use crate::battle::action::battle_action::{ActionId, InTree};
use crate::battle::action::damage_type::DamageType;
use build::Build;
pub use fields::{inert_effect, lasting};

pub struct ActionRows {
    tables: Arc<GameTables>,
    records: Arc<BattleRecords>,
}

impl ActionRows {
    pub fn new(tables: Arc<GameTables>, records: Arc<BattleRecords>) -> Self {
        ActionRows { tables, records }
    }

    pub fn tables(&self) -> &GameTables {
        &self.tables
    }

    pub fn records(&self) -> &BattleRecords {
        &self.records
    }

    /// The action a row names, and every action it names in turn, built for one entity.
    pub fn build(&self, name: &str, binding: &dyn ActionBinding) -> Built<InTree<ActionId>> {
        let mut build = Build::new(self, binding);
        let root = build.action_named(name)?;
        Ok(InTree {
            tree: build.into_tree(),
            value: root,
        })
    }

    /// Builds a damage type row, its switches and the actions it runs, for one owner; None for no
    /// name.
    pub fn damage_type(
        &self,
        name: Option<&str>,
        binding: &dyn ActionBinding,
    ) -> Built<Option<InTree<DamageType>>> {
        let Some(name) = name else {
            return Ok(None);
        };
        let written = Value::String(name.to_owned());
        let mut build = Build::new(self, binding);
        let built = match build.damage_type_of(Some(crsim_tables::JNode::new(&written))) {
            Err(Failure::Mistyped(m)) => return Err(Failure::unsupported(format!("{name} {m}"))),
            other => other?,
        };
        Ok(built.map(|value| InTree {
            tree: build.into_tree(),
            value,
        }))
    }

    /// Whether an action row only plays an effect, looping or not.
    pub fn plays_effect(&self, name: &str) -> Built<bool> {
        Ok(self.tables.action(name)?.class_type == "ActionPlayEffect")
    }

    /// The bits of a list of game tags, each its row's index in the game tags table.
    pub fn tag_mask(&self, names: &str) -> Built<i64> {
        let mut mask = 0i64;
        for name in names.split(',') {
            let tag = crsim_tables::num_parse::trim(name);
            if tag.is_empty() {
                continue;
            }
            let table = self.tables.table("game_tags")?;
            if !table.has(tag) {
                return Err(Failure::argument(format!("no game tag {tag}")));
            }
            mask |= 1i64.wrapping_shl(table.row(tag)?.index() as u32);
        }
        Ok(mask)
    }
}
