//! Resolves the load model as the client does after loading, into each row's typed columns:
//!
//! - a column is read from a row's layers top down; the first layer that has it answers (a CSV
//!   layer has every column of its file, an empty cell included);
//! - `[EXT.Name]` with `Base = "TOKEN.Other"` stacks the row's layers on its base's layers as they
//!   stood when the EXT was linked (`link`); a character or building base is looked up in both;
//! - a two-element `[op, n]` array (`= + - * / %`) in an inherited row resolves once against the
//!   base's value, in 32-bit integers with truncating division;
//! - the patch tables apply last: the target row of the patch's name gets the base row's layers
//!   and the patch body on top;
//! - an inline table in a reference column becomes an embedded row of the target table, named by
//!   its Name or `<row>_<column>[<index>]`, replacing a row of that name;
//! - CSV cells are typed by the column's declared type, TOML values by the class loader's kind.

mod link;
mod operators;
mod read;
mod typing;

use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;

use crate::model::{Layer, LoadModel, RowKey, Source};
use crate::schema::{ExtLink, Schema};
use crate::value::{Map, Value};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Link {
    None,
    At(f64),
    Dropped,
    Unlinked,
    EndOfLoad,
    Finalize,
    Embedded,
}

pub struct Row {
    pub origin: Source,
    pub own: Vec<usize>,
    pub inherited: Vec<usize>,
    pub link: Link,
}

pub struct Resolver<'s> {
    schema: &'s Schema,
    layers: Vec<Layer>,
    manifest: Map,
    /// The rows by table key and name, in creation order.
    pub rows: IndexMap<RowKey, Row>,
    combined: Vec<String>,
    reference_tables: HashMap<String, String>,
    array_read: HashSet<(String, String)>,
    action_table: String,
    action_columns: HashSet<String>,
    by_class_type: HashMap<String, String>,
    /// The tables whose class is keyed by ClassType: the only ones where a ClassType picks a class.
    class_type_tables: HashSet<String>,
    csv_headers: HashMap<String, HashSet<String>>,
    /// Per table, per column, the type its CSV declares (the first file and position).
    csv_types: HashMap<String, HashMap<String, Option<String>>>,
    /// Per file, per column, the declared type of its first position.
    csv_file_types: HashMap<String, HashMap<String, Option<String>>>,
}

impl<'s> Resolver<'s> {
    pub fn new(model: LoadModel<'s>, schema: &'s Schema) -> Resolver<'s> {
        let mut by_class_type = HashMap::new();
        for (name, c) in &schema.classes {
            if let Some(ct) = &c.classtype {
                by_class_type.insert(ct.clone(), name.clone());
            }
        }
        let class_type_tables = schema
            .table_classes
            .iter()
            .filter(|(_, classes)| {
                classes.iter().any(|n| {
                    schema
                        .classes
                        .get(n)
                        .is_some_and(|c| c.key.as_deref() == Some("ClassType"))
                })
            })
            .map(|(t, _)| t.clone())
            .collect();
        let mut csv_headers = HashMap::new();
        let mut csv_file_types: HashMap<String, HashMap<String, Option<String>>> = HashMap::new();
        for (file, columns) in &model.csv_columns {
            csv_headers.insert(file.clone(), columns.iter().map(|c| c.0.clone()).collect());
            let types = csv_file_types.entry(file.clone()).or_default();
            for (name, kind) in columns {
                types.entry(name.clone()).or_insert_with(|| kind.clone());
            }
        }
        let mut csv_types: HashMap<String, HashMap<String, Option<String>>> = HashMap::new();
        for (file, table) in &model.csv_tables {
            let types = csv_types.entry(table.clone()).or_default();
            for (name, kind) in &model.csv_columns[file] {
                types.entry(name.clone()).or_insert_with(|| kind.clone());
            }
        }
        let rows = model
            .rows
            .into_iter()
            .map(|(k, m)| {
                (
                    k,
                    Row {
                        origin: m.created_by,
                        own: m.layers,
                        inherited: Vec::new(),
                        link: Link::None,
                    },
                )
            })
            .collect();
        Resolver {
            schema,
            layers: model.layers,
            manifest: model.manifest,
            rows,
            combined: schema
                .combined_characters
                .iter()
                .map(i64::to_string)
                .collect(),
            reference_tables: schema
                .reference_tables
                .iter()
                .map(|(c, t)| (c.clone(), t.to_string()))
                .collect(),
            array_read: schema
                .array_read_csv_columns
                .iter()
                .flat_map(|(t, cs)| cs.iter().map(move |c| (t.clone(), c.clone())))
                .collect(),
            action_table: schema.action_table(),
            action_columns: schema.action_columns(),
            by_class_type,
            class_type_tables,
            csv_headers,
            csv_types,
            csv_file_types,
        }
    }

    /// Resolves every row: links, patches, embedded rows.
    pub fn resolve(mut self) -> Self {
        if self.schema.ext_link == ExtLink::Deferred {
            self.link_deferred();
        } else {
            let keys: Vec<RowKey> = self.rows.keys().cloned().collect();
            for key in keys {
                self.link_ext(&key, &mut Vec::new());
            }
        }
        self.rows.retain(|_, r| r.link != Link::Dropped);
        self.apply_patches();
        let snapshot: Vec<(String, Vec<usize>)> = self
            .rows
            .iter()
            .filter(|(_, r)| r.origin != Source::Embedded)
            .map(|(k, _)| (k.1.clone(), self.stack(k, None)))
            .collect();
        for (name, stack) in snapshot {
            self.embed(&name, &stack);
        }
        self
    }

    /// The layers a reader sees, bottom first; `upto` limits the own layers to those loaded by then.
    fn stack(&self, key: &RowKey, upto: Option<f64>) -> Vec<usize> {
        let row = &self.rows[key];
        let own = row
            .own
            .iter()
            .filter(|l| upto.is_none_or(|u| self.layers[**l].seq <= u));
        row.inherited.iter().chain(own).copied().collect()
    }

    fn new_layer(&mut self, like: usize, source: Source, values: Map) -> usize {
        let (seq, file) = (self.layers[like].seq, self.layers[like].file.clone());
        self.layers.push(Layer {
            seq,
            source,
            file,
            values,
            resolved: Map::new(),
        });
        self.layers.len() - 1
    }

    fn apply_patches(&mut self) {
        let mut tables: Vec<i64> = self
            .schema
            .patch_targets
            .keys()
            .filter_map(|k| k.parse().ok())
            .collect();
        tables.sort();
        for patch_table in tables {
            let patch_key = patch_table.to_string();
            let target = self.schema.patch_targets[&patch_key].to_string();
            let keys: Vec<RowKey> = self
                .rows
                .keys()
                .filter(|k| k.0 == patch_key)
                .cloned()
                .collect();
            for key in keys {
                let body = self.rows[&key].own[0];
                let base_name = self.layers[body]
                    .values
                    .get("Base")
                    .cloned()
                    .unwrap_or(Value::Null);
                let mut values = self.layers[body].values.clone();
                values.shift_remove("Base");
                let layer = self.new_layer(body, Source::Patch, values);
                let mut row = Row {
                    origin: Source::Patch,
                    own: vec![layer],
                    inherited: Vec::new(),
                    link: Link::Finalize,
                };
                if base_name.truthy() {
                    let base = (target.clone(), base_name.name_text());
                    if !self.rows.contains_key(&base) {
                        continue; // the patch does nothing
                    }
                    let stack = self.stack(&base, None);
                    if stack.is_empty() {
                        continue;
                    }
                    self.resolve_operators(layer, &stack);
                    row.inherited = stack;
                }
                self.rows.insert((target.clone(), key.1.clone()), row);
            }
        }
    }

    fn reference_target(&self, column: &str) -> Option<String> {
        if let Some(t) = self.reference_tables.get(column) {
            return Some(t.clone());
        }
        self.action_columns
            .contains(column)
            .then(|| self.action_table.clone())
    }

    fn embed(&mut self, row_name: &str, stack: &[usize]) {
        for &l in stack {
            let entries: Vec<(String, Value)> = self.layers[l]
                .values
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            for (column, v) in entries {
                let Some(target) = self.reference_target(&column) else {
                    continue;
                };
                let items: Vec<(Option<usize>, Value)> = match v {
                    Value::Map(_) => vec![(None, v)],
                    Value::List(list) => list
                        .into_iter()
                        .enumerate()
                        .map(|(i, x)| (Some(i), x))
                        .collect(),
                    _ => continue,
                };
                for (index, item) in items {
                    let Value::Map(body) = item else { continue };
                    let name = match body.get("Name") {
                        Some(n) if n.truthy() => n.name_text(),
                        _ => format!(
                            "{row_name}_{column}{}",
                            index.map(|i| i.to_string()).unwrap_or_default()
                        ),
                    };
                    let layer = self.new_layer(l, Source::Embedded, body);
                    let row = Row {
                        origin: Source::Embedded,
                        own: vec![layer],
                        inherited: Vec::new(),
                        link: Link::Embedded,
                    };
                    self.rows.insert((target.clone(), name.clone()), row);
                    self.embed(&name, &[layer]);
                }
            }
        }
    }
}
