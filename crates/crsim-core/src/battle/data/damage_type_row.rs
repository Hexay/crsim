//! A damage type as the game's one damage type class holds it, read from a named row or a table
//! written inline.

use std::collections::BTreeSet;

use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::{is_whole, shape};
use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

use super::failure::{Built, Failure};

/// How a column writes its damage type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Form {
    Inline,
    Named,
    UnknownRow,
    Other,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "DamageTypeRow", rename_all = "camelCase")]
pub struct DamageTypeRow {
    pub form: Form,
    pub name: Option<String>,
    pub fields: Vec<String>,
    #[serde(serialize_with = "json_nodes")]
    pub columns: Map<String, Value>,
}

/// The census writes a JsonNode as {"$json": node}.
fn json_nodes<S: Serializer>(columns: &Map<String, Value>, s: S) -> Result<S::Ok, S::Error> {
    let wrapped: Map<String, Value> = columns
        .iter()
        .map(|(k, v)| {
            let mut node = Map::new();
            node.insert("$json".into(), v.clone());
            (k.clone(), Value::Object(node))
        })
        .collect();
    wrapped.serialize(s)
}

impl DamageTypeRow {
    /// True when the type was read: a table written inline or a row the damage types table has.
    pub fn read(&self) -> bool {
        self.form == Form::Inline || self.form == Form::Named
    }

    /// True when the column names a damage types row, whether the table has that row or not.
    pub fn named(&self) -> bool {
        self.form == Form::Named || self.form == Form::UnknownRow
    }

    /// Its BaseDamage; 0 when it leaves it out.
    pub fn base_damage(&self) -> Built<i32> {
        self.amount("BaseDamage", 0)
    }

    /// Its TowerDamage; `none` when it leaves it out.
    pub fn tower_damage(&self, none: i32) -> Built<i32> {
        self.amount("TowerDamage", none)
    }

    /// Its 17.456 BuildingDamage; `none` when it leaves it out.
    pub fn building_damage(&self, none: i32) -> Built<i32> {
        self.amount("BuildingDamage", none)
    }

    /// Its Flags, written as one comma-separated text or as a list of names; none when left out.
    pub fn flags(&self) -> BTreeSet<String> {
        let written = self.column("Flags");
        let mut names = Vec::new();
        match written {
            Some(w) if w.is_array() => names.extend(w.elements().map(|f| f.as_text())),
            Some(w) if !w.is_null() => {
                names.extend(w.as_text().split(',').map(str::to_owned));
            }
            _ => {}
        }
        names
            .iter()
            .filter(|f| !f.chars().all(char::is_whitespace))
            .map(|f| crsim_tables::num_parse::trim(f).to_owned())
            .collect()
    }

    /// The action it runs on the hit's source, as the column writes it; None for none.
    pub fn action_on_source(&self) -> Option<JNode<'_>> {
        self.column("ActionOnSource")
    }

    /// The action it runs on the hit's target, as the column writes it; None for none.
    pub fn action_on_target(&self) -> Option<JNode<'_>> {
        self.column("ActionOnTarget")
    }

    fn column(&self, field: &str) -> Option<JNode<'_>> {
        self.columns.get(field).map(JNode::new)
    }

    fn amount(&self, field: &str, fallback: i32) -> Built<i32> {
        let Some(value) = self.column(field) else {
            return Ok(fallback);
        };
        if value.is_null() || value.is_textual() && value.as_text().is_empty() {
            return Ok(fallback);
        }
        if !is_whole(value) {
            let owner = match &self.name {
                None => "a damage type written inline".to_owned(),
                Some(name) => format!("the damage type {name}"),
            };
            return Err(Failure::unsupported(format!(
                "{owner} sets {field} to {} where a number is read, which is not modelled",
                shape(value)
            )));
        }
        Ok(value.as_int())
    }
}
