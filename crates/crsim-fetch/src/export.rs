//! The resolved rows written as the game tables: one document per exported table (a header, then
//! its rows by name in creation order with index, class, global id where the table has one, and
//! typed columns sorted by name), and the action graph (`actions`).

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::game_files::GameFiles;
use crate::resolve::Resolver;
use crate::schema::{Schema, is_digits};
use crate::value::{Map, Value};
use crate::{Error, csv};

/// The fixed global ids, in the logic files of a set.
const GLOBAL_IDS: &str = "csv_logic/global_ids_oldformat.csv";

/// Fixed global ids by (type, row name).
type FixedIds = HashMap<(String, String), i64>;

/// A resolved row as written: table key, name, class short name and columns sorted by name.
struct Written {
    table: String,
    name: String,
    class: Option<String>,
    columns: Map,
}

pub struct Export<'a> {
    schema: &'a Schema,
    files: &'a GameFiles,
    rows: Vec<Written>,
}

fn short_name(cls: &str) -> String {
    cls.rsplit('.').next().unwrap_or(cls).to_owned()
}

fn obj(entries: Vec<(&str, Value)>) -> Value {
    Value::Map(
        entries
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect(),
    )
}

impl<'a> Export<'a> {
    pub fn new(schema: &'a Schema, files: &'a GameFiles, resolver: &Resolver) -> Export<'a> {
        let rows = resolver
            .rows
            .keys()
            .map(|key| {
                let sorted: BTreeMap<String, Value> = resolver.columns(key).into_iter().collect();
                Written {
                    table: key.0.clone(),
                    name: key.1.clone(),
                    class: resolver.row_class(key).map(|c| short_name(&c)),
                    columns: sorted.into_iter().collect(),
                }
            })
            .collect();
        Export {
            schema,
            files,
            rows,
        }
    }

    /// Every document, by file name without the extension, in the order written.
    pub fn documents(&self) -> Result<Vec<(String, Value)>, Error> {
        let mut out = Vec::new();
        let ids = self.fixed_ids()?;
        for (name, table) in &self.schema.export_tables {
            out.push((name.clone(), self.table(table, name, &ids)?));
        }
        out.push(("actions".to_owned(), self.actions()));
        Ok(out)
    }

    fn table(&self, table: &str, name: &str, ids: &Option<FixedIds>) -> Result<Value, Error> {
        let id_type = self.schema.global_id_types.get(name);
        let mut rows = Map::new();
        for (index, w) in self.rows.iter().filter(|w| w.table == table).enumerate() {
            let mut row = vec![
                ("index", Value::Int(index as i64)),
                ("class", w.class.clone().map_or(Value::Null, Value::Str)),
            ];
            if let Some(t) = id_type {
                let ids = ids
                    .as_ref()
                    .ok_or_else(|| Error(format!("the global ids need {GLOBAL_IDS}")))?;
                let fixed = ids.get(&(t.clone(), w.name.clone())).copied();
                row.push((
                    "global_id",
                    Value::Int(fixed.unwrap_or_else(|| fnv1a32(&format!("{t}{}", w.name)))),
                ));
            }
            row.push(("columns", Value::Map(w.columns.clone())));
            rows.insert(w.name.clone(), obj(row));
        }
        let id = if is_digits(table) {
            table
                .parse()
                .map_or_else(|_| Value::Str(table.to_owned()), Value::Int)
        } else {
            Value::Str(table.to_owned())
        };
        Ok(obj(vec![
            ("table", Value::Str(name.to_owned())),
            ("id", id),
            ("version", Value::Str(self.files.data_version.clone())),
            ("content_sha", Value::Str(self.files.content_sha.clone())),
            ("rows", Value::Map(rows)),
        ]))
    }

    /// The fixed ids by (type, row name), when the set has the file.
    fn fixed_ids(&self) -> Result<Option<FixedIds>, Error> {
        let Some(text) = self.files.text(GLOBAL_IDS) else {
            return Ok(None);
        };
        let records =
            csv::split_line_records(text).map_err(|e| Error(format!("{GLOBAL_IDS}: {e}")))?;
        let mut ids = HashMap::new();
        for r in records.iter().skip(2) {
            let bad = || Error(format!("{GLOBAL_IDS}: a malformed record {r:?}"));
            let (Some(id), Some(name), Some(kind)) = (r.first(), r.get(1), r.get(2)) else {
                return Err(bad());
            };
            let id: i128 = id.trim().parse().map_err(|_| bad())?;
            ids.insert((kind.clone(), name.clone()), id as i64);
        }
        Ok(Some(ids))
    }

    fn actions(&self) -> Value {
        let action_table = self.schema.action_table();
        let action_classes = self.schema.action_reference_classes();
        let mut full: HashMap<String, &str> = HashMap::new();
        for name in self.schema.classes.keys() {
            full.insert(short_name(name), name);
        }
        let all_columns = self.schema.action_columns();
        let names: HashSet<&str> = self
            .rows
            .iter()
            .filter(|w| w.table == action_table)
            .map(|w| w.name.as_str())
            .collect();
        let mut columns_of: HashMap<&str, HashSet<String>> = HashMap::new();
        let mut references = Vec::new();
        let mut actions = Map::new();
        for w in &self.rows {
            let cls = w.class.as_ref().and_then(|c| full.get(c).copied());
            let columns = match cls {
                None => &all_columns,
                Some(c) => &*columns_of
                    .entry(c)
                    .or_insert_with(|| self.class_action_columns(c, &action_classes)),
            };
            let mut fields = Map::new();
            for (column, v) in &w.columns {
                let v = if columns.contains(column) {
                    let r = Reference {
                        table: &w.table,
                        row: &w.name,
                        column,
                        names: &names,
                    };
                    r.resolve(v, &mut references)
                } else {
                    v.clone()
                };
                fields.insert(column.clone(), v);
            }
            if w.table == action_table {
                let class_type = fields.get("ClassType").cloned().unwrap_or(Value::Null);
                let class = w.class.clone().map_or(Value::Null, Value::Str);
                actions.insert(
                    w.name.clone(),
                    obj(vec![
                        ("class", class),
                        ("ClassType", class_type),
                        ("fields", Value::Map(fields)),
                    ]),
                );
            }
        }
        obj(vec![
            ("table", Value::Str("actions".into())),
            ("version", Value::Str(self.files.data_version.clone())),
            ("content_sha", Value::Str(self.files.content_sha.clone())),
            ("actions", Value::Map(actions)),
            ("references", Value::List(references)),
        ])
    }

    /// The action columns a class or one of its parents declares.
    fn class_action_columns(&self, cls: &str, action_classes: &HashSet<&str>) -> HashSet<String> {
        let mut out = HashSet::new();
        let mut c = Some(cls.to_owned());
        while let Some(d) = c.as_ref().and_then(|n| self.schema.classes.get(n)) {
            out.extend(
                d.refs
                    .iter()
                    .filter(|(_, t)| action_classes.contains(t.as_str()))
                    .map(|(f, _)| f.clone()),
            );
            c = d.parent.clone();
        }
        out
    }
}

struct Reference<'r> {
    table: &'r str,
    row: &'r str,
    column: &'r str,
    names: &'r HashSet<&'r str>,
}

impl Reference<'_> {
    fn resolve(&self, v: &Value, references: &mut Vec<Value>) -> Value {
        let action = |name: String| obj(vec![("action", Value::Str(name))]);
        if let Value::List(list) = v {
            let out = list
                .iter()
                .enumerate()
                .filter_map(|(i, x)| self.target(Some(i), x, references));
            return Value::List(out.map(action).collect());
        }
        self.target(None, v, references).map_or(Value::Null, action)
    }

    /// The action a value names, recording the reference; None when it names none.
    fn target(
        &self,
        index: Option<usize>,
        v: &Value,
        references: &mut Vec<Value>,
    ) -> Option<String> {
        let (name, written) = match v {
            Value::Map(inline) => match inline.get("Name") {
                Some(n) if n.truthy() => (n.name_text(), "inline"),
                _ => (
                    format!(
                        "{}_{}{}",
                        self.row,
                        self.column,
                        index.map(|i| i.to_string()).unwrap_or_default()
                    ),
                    "inline",
                ),
            },
            Value::Str(s) => (s.clone(), "name"),
            _ => return None,
        };
        if name.is_empty() || !self.names.contains(name.as_str()) {
            return None;
        }
        references.push(Value::List(vec![
            Value::Str(self.table.to_owned()),
            Value::Str(self.row.to_owned()),
            Value::Str(self.column.to_owned()),
            index.map_or(Value::Null, |i| Value::Int(i as i64)),
            Value::Str(name.clone()),
            Value::Str(written.to_owned()),
        ]));
        Some(name)
    }
}

/// FNV-1a 32 of the UTF-8 bytes of text, as a signed 32-bit integer.
pub fn fnv1a32(text: &str) -> i64 {
    let mut h: u32 = 0x811c_9dc5;
    for b in text.bytes() {
        h = (h ^ b as u32).wrapping_mul(0x0100_0193);
    }
    h as i32 as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv1a32_signed() {
        assert_eq!(fnv1a32(""), 0x811c_9dc5u32 as i32 as i64);
        assert_eq!(fnv1a32("a"), 0xe40c_292cu32 as i32 as i64);
    }
}
