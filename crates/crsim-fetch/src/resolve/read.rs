//! Reading a resolved row's columns, each typed as its reader gets it.

use indexmap::IndexSet;

use super::Resolver;
use super::typing::{base_kind, csv_value, is_list, toml_value};
use crate::model::{RowKey, Source};
use crate::schema::is_digits;
use crate::value::{Map, Value};

impl Resolver<'_> {
    /// The row's columns, typed, in first-seen order down the stack.
    pub fn columns(&self, key: &RowKey) -> Map {
        let stack = self.stack(key, None);
        let seen: IndexSet<&String> = stack
            .iter()
            .flat_map(|l| self.layers[*l].values.keys())
            .collect();
        let mut out = Map::new();
        for column in seen {
            if let Some(v) = self.read(key, &stack, column) {
                out.insert(column.clone(), v);
            }
        }
        out
    }

    /// The class of a row: in a ClassType-keyed table the ClassType a TOML layer names, else (and
    /// when it names none) its table's one class.
    pub fn row_class(&self, key: &RowKey) -> Option<String> {
        self.class_of(&key.0, &self.stack(key, None))
    }

    fn class_of(&self, table: &str, stack: &[usize]) -> Option<String> {
        if self.class_type_tables.contains(table) {
            for l in stack.iter().rev() {
                if let Some(Value::Str(ct)) = self.layers[*l].values.get("ClassType")
                    && let Some(c) = self.by_class_type.get(ct)
                {
                    return Some(c.clone());
                }
            }
        }
        let classes = is_digits(table)
            .then(|| self.schema.table_classes.get(table))
            .flatten()?;
        (classes.len() == 1).then(|| classes[0].clone())
    }

    fn layer_has(&self, layer: usize, column: &str) -> bool {
        let l = &self.layers[layer];
        if l.source == Source::Csv {
            let header = self.csv_headers.get(&l.file);
            return header.is_some_and(|h| h.contains(column)) && l.values.contains_key(column);
        }
        l.values.contains_key(column)
    }

    /// The first layer from the top that has the column.
    pub(super) fn raw_layer(&self, stack: &[usize], column: &str) -> Option<usize> {
        stack
            .iter()
            .rev()
            .copied()
            .find(|l| self.layer_has(*l, column))
    }

    pub(super) fn stored(&self, layer: usize, column: &str) -> &Value {
        let l = &self.layers[layer];
        l.resolved
            .get(column)
            .or_else(|| l.values.get(column))
            .unwrap_or(&Value::Null)
    }

    fn array_read(&self, table: &str, column: &str) -> bool {
        self.array_read
            .contains(&(table.to_owned(), column.to_owned()))
    }

    fn read(&self, key: &RowKey, stack: &[usize], column: &str) -> Option<Value> {
        let layer = self.raw_layer(stack, column)?;
        let v = self.stored(layer, column);
        if self.layers[layer].source == Source::Csv {
            let file = &self.layers[layer].file;
            let types = self.csv_file_types.get(file);
            let mut declared = types.and_then(|t| t.get(column)).cloned().flatten();
            if self.array_read(&key.0, column) && !is_list(declared.as_deref()) {
                declared = Some(format!("{}Array", declared.unwrap_or_default()));
            }
            return Some(csv_value(declared.as_deref(), v));
        }
        let (kind, list) = self.column_type(key, stack, column);
        Some(toml_value(kind.as_deref(), list, v))
    }

    /// The reader of a TOML-set column: the type the table's CSV declares (a list for an
    /// array-read column), else the kind the row class's loader reads it with, never a list.
    fn column_type(&self, key: &RowKey, stack: &[usize], column: &str) -> (Option<String>, bool) {
        let declared = self
            .csv_types
            .get(&key.0)
            .and_then(|t| t.get(column))
            .cloned()
            .flatten();
        if let Some(d) = declared.filter(|d| !d.is_empty()) {
            let list = is_list(Some(&d)) || self.array_read(&key.0, column);
            return (base_kind(Some(&d)).map(str::to_owned), list);
        }
        let kind = self.class_of(&key.0, stack).and_then(|cls| {
            let tables = self.schema.loader_kinds.get(&cls)?;
            tables.get(&key.0)?.get(column).cloned()
        });
        let known = |k: &String| matches!(k.as_str(), "int" | "bool" | "float" | "string");
        (kind.filter(known), false)
    }
}
