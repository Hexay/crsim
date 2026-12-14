//! The one reader of the game's damage type class: the damage types table's rows, and the tables
//! a column writes inline in place of a row's name.

use crsim_tables::JNode;
use crsim_tables::battle::data::game_tables::GameTables;
use serde_json::Map;

use super::damage_type_row::{DamageTypeRow, Form};
use super::failure::Built;

pub const DAMAGE_TYPES: &str = "damage_types";

#[derive(Debug, Default)]
pub struct DamageTypeRecords {}

impl DamageTypeRecords {
    pub fn new() -> Self {
        DamageTypeRecords::default()
    }

    /// The damage type a column writes; None when the column writes none (left out, null or an
    /// empty cell). A name the table has no row of and a value of another form are answered as
    /// such, for the column's reader to refuse.
    pub fn damage_type(
        &self,
        tables: &GameTables,
        written: Option<JNode<'_>>,
    ) -> Built<Option<DamageTypeRow>> {
        let Some(written) = written else {
            return Ok(None);
        };
        if written.is_null()
            || written.is_missing_node()
            || written.is_textual() && written.as_text().is_empty()
        {
            return Ok(None);
        }
        if written.is_object() {
            let mut fields = Vec::new();
            let mut columns = Map::new();
            for (key, value) in written.fields() {
                fields.push(key.to_owned());
                if let Some(v) = value.0 {
                    columns.insert(key.to_owned(), v.clone());
                }
            }
            return Ok(Some(row(Form::Inline, None, fields, columns)));
        }
        if written.is_textual() {
            let types = tables.table(DAMAGE_TYPES)?;
            let name = written.as_text();
            if !types.has(&name) {
                return Ok(Some(row(
                    Form::UnknownRow,
                    Some(name),
                    Vec::new(),
                    Map::new(),
                )));
            }
            let named = types.row(&name)?;
            return Ok(Some(row(
                Form::Named,
                Some(named.name().to_owned()),
                named.set_columns(),
                named.columns().clone(),
            )));
        }
        Ok(Some(row(Form::Other, None, Vec::new(), Map::new())))
    }
}

fn row(
    form: Form,
    name: Option<String>,
    fields: Vec<String>,
    columns: Map<String, serde_json::Value>,
) -> DamageTypeRow {
    DamageTypeRow {
        form,
        name,
        fields,
        columns,
    }
}
