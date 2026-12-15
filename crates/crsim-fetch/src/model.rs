//! Every row of a data set as the client's loaders stack it, before any rule is applied: a row is
//! a stack of layers, one per source that touches it, in load order (the table's CSV row, its
//! registered TOML section, then manifest sections, then chaos sections). Nothing is merged or
//! resolved here; that is `resolve`. A CSV layer holds every column as the cells down the row's
//! lines (null where a line is shorter); a TOML layer holds the keys its section sets.

use std::collections::HashSet;

use indexmap::IndexMap;

use crate::game_files::{GameFiles, MANIFEST};
use crate::schema::{Schema, is_digits};
use crate::toml_doc::{self, client_map};
use crate::value::{Map, Value};
use crate::{Error, csv};

/// The section type of an inheriting row: `[EXT.Name]` with `Base = "TOKEN.Other"`.
pub const EXT: &str = "EXT";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Csv,
    RegisteredToml,
    Patch,
    Manifest,
    Chaos,
    Ext,
    Embedded,
}

pub struct Layer {
    pub seq: f64,
    pub source: Source,
    pub file: String,
    pub values: Map,
    /// Operator values resolved at link time, by column.
    pub resolved: Map,
}

pub struct ModelRow {
    pub created_by: Source,
    pub layers: Vec<usize>,
}

pub type RowKey = (String, String);

pub struct LoadModel<'s> {
    schema: &'s Schema,
    pub layers: Vec<Layer>,
    /// The rows by table key and name, in creation order.
    pub rows: IndexMap<RowKey, ModelRow>,
    /// Each loaded CSV file's columns in order, as (name, declared type).
    pub csv_columns: IndexMap<String, Vec<(String, Option<String>)>>,
    /// The table key each loaded CSV file was registered to, in load order.
    pub csv_tables: IndexMap<String, String>,
    pub manifest: Map,
}

impl<'s> LoadModel<'s> {
    /// The registered files in registration order, then the manifest's files, then the chaos data.
    pub fn build(schema: &'s Schema, files: &GameFiles) -> Result<LoadModel<'s>, Error> {
        let manifest = read_toml(MANIFEST, files.text(MANIFEST).unwrap_or_default())?;
        let mut model = LoadModel {
            schema,
            layers: Vec::new(),
            rows: IndexMap::new(),
            csv_columns: IndexMap::new(),
            csv_tables: IndexMap::new(),
            manifest,
        };
        model.registered(files)?;
        let manifest = model.manifest.clone();
        model.manifest_files(files, &manifest, Source::Manifest)?;
        model.chaos_assets(files)?;
        if let Some(path) = &schema.chaos_manifest {
            let text = files.text(path).ok_or_else(|| {
                Error(format!(
                    "the schema names the chaos manifest {path}, which the set has not"
                ))
            })?;
            model.manifest_files(files, &read_toml(path, text)?, Source::Chaos)?;
        }
        Ok(model)
    }

    fn registered(&mut self, files: &GameFiles) -> Result<(), Error> {
        let mut loaded = HashSet::new();
        for entry in self
            .schema
            .registrations
            .iter()
            .filter(|r| r.kind != "manifest files")
        {
            let key = entry.table_key();
            for file in &entry.files {
                // a file the client registers twice is loaded once
                if !loaded.insert((file.clone(), key.clone())) {
                    continue;
                }
                let Some(text) = files.text(file) else {
                    continue;
                };
                if file.ends_with(".csv") {
                    self.csv_file(file, &key, text)?;
                } else if file.ends_with(".toml") {
                    self.table_toml(file, &key, text)?;
                }
            }
        }
        Ok(())
    }

    fn csv_file(&mut self, file: &str, key: &str, text: &str) -> Result<(), Error> {
        let lines = csv::records(text).map_err(|e| Error(format!("{file}: {e}")))?;
        let header = lines.first().cloned().unwrap_or_default();
        let types = lines.get(1).cloned().unwrap_or_default();
        self.csv_tables.insert(file.to_owned(), key.to_owned());
        let columns = header
            .iter()
            .enumerate()
            .map(|(i, h)| (h.clone(), types.get(i).cloned()))
            .collect();
        self.csv_columns.insert(file.to_owned(), columns);
        for (name, own) in csv::named_rows(&lines[lines.len().min(2)..]) {
            let width = own
                .iter()
                .map(|c| c.len())
                .max()
                .unwrap_or(0)
                .max(header.len());
            let mut values = Map::new();
            for i in 0..width {
                let cells = own
                    .iter()
                    .map(|c| c.get(i).map_or(Value::Null, |s| Value::Str(s.clone())))
                    .collect();
                let column = header.get(i).cloned().unwrap_or_else(|| format!("#{i}"));
                values.insert(column, Value::List(cells));
            }
            self.layer(key, name, file, Source::Csv, values);
        }
        Ok(())
    }

    fn table_toml(&mut self, file: &str, key: &str, text: &str) -> Result<(), Error> {
        let doc = client_map(read_toml(file, text)?);
        let patch = is_digits(key) && self.schema.patch_targets.contains_key(key);
        for (name, body) in doc {
            let body = section(file, &name, body)?;
            if self.schema.type_tokens.contains_key(&name) || name == EXT {
                self.typed(file, &name, body, Source::RegisteredToml)?;
            } else {
                let source = if patch {
                    Source::Patch
                } else {
                    Source::RegisteredToml
                };
                self.layer(key, &name, file, source, body);
            }
        }
        Ok(())
    }

    fn manifest_files(
        &mut self,
        files: &GameFiles,
        listing: &Map,
        source: Source,
    ) -> Result<(), Error> {
        let mut order: Vec<String> = Vec::new();
        for entry in listing.values() {
            let path = entry
                .as_map()
                .and_then(|m| m.get("Path"))
                .and_then(Value::as_str);
            let path =
                path.ok_or_else(|| Error(format!("a manifest entry without a Path: {entry:?}")))?;
            if !order.iter().any(|p| p == path) {
                order.push(path.to_owned());
            }
        }
        for file in order {
            let text = files.text(&file).ok_or_else(|| {
                Error(format!("the manifest lists {file}, which the set has not"))
            })?;
            let doc = client_map(read_toml(&file, text)?);
            for (token, sections) in doc {
                // any other token: the client faults on the section, which makes no row
                if self.schema.type_tokens.contains_key(&token) || token == EXT {
                    let sections = section(&file, &token, sections)?;
                    self.typed(&file, &token, sections, source)?;
                }
            }
        }
        Ok(())
    }

    /// Each data asset's data member is loaded as a manifest file is; one without it adds nothing.
    fn chaos_assets(&mut self, files: &GameFiles) -> Result<(), Error> {
        let Some(db) = &self.schema.asset_database else {
            return Ok(());
        };
        for asset in &files.chaos_assets {
            let doc = crate::value::client_json(&asset.text)
                .map_err(|e| Error(format!("{}: {e}", asset.path)))?;
            let Some(Value::Map(data)) = doc.get(&db.data_member) else {
                continue;
            };
            for (token, sections) in data {
                if !self.schema.type_tokens.contains_key(token) && token != EXT {
                    continue;
                }
                let Value::Map(sections) = sections else {
                    return Err(Error(format!(
                        "{}: the {token} sections are not an object",
                        asset.path
                    )));
                };
                if let Some((name, _)) = sections.iter().find(|(_, v)| v.as_map().is_none()) {
                    return Err(Error(format!(
                        "{}: the section {token}.{name} is not an object",
                        asset.path
                    )));
                }
                self.typed(&asset.path, token, sections.clone(), Source::Chaos)?;
            }
        }
        Ok(())
    }

    fn typed(
        &mut self,
        file: &str,
        token: &str,
        sections: Map,
        source: Source,
    ) -> Result<(), Error> {
        for (name, body) in sections {
            let body = section(file, &format!("{token}.{name}"), body)?;
            if token == EXT {
                let tok = body
                    .get("Base")
                    .and_then(Value::as_str)
                    .and_then(|b| b.split_once('.'))
                    .map(|(t, _)| t);
                // a Base naming no type token: dropped without a message
                let Some(table) = tok.and_then(|t| self.schema.token(t)) else {
                    continue;
                };
                self.layer(&table, &name, file, Source::Ext, body);
                continue;
            }
            let table = self.schema.type_tokens[token];
            let key = table.to_string();
            if self.schema.spell_tables.contains(&table)
                && self.csv_tables.values().any(|t| *t == key)
                && !self.rows.contains_key(&(key.clone(), name.clone()))
            {
                continue; // a spell section needs its row in the spells CSV
            }
            self.layer(&key, &name, file, source, body);
        }
        Ok(())
    }

    fn layer(&mut self, table: &str, name: &str, file: &str, source: Source, values: Map) {
        let seq = (self.layers.len() + 1) as f64;
        self.layers.push(Layer {
            seq,
            source,
            file: file.to_owned(),
            values,
            resolved: Map::new(),
        });
        let row = self
            .rows
            .entry((table.to_owned(), name.to_owned()))
            .or_insert_with(|| ModelRow {
                created_by: source,
                layers: Vec::new(),
            });
        row.layers.push(self.layers.len() - 1);
    }
}

fn read_toml(file: &str, text: &str) -> Result<Map, Error> {
    toml_doc::read(text).map_err(|e| Error(format!("{file}: {e}")))
}

fn section(file: &str, name: &str, body: Value) -> Result<Map, Error> {
    match body {
        Value::Map(m) => Ok(m),
        _ => Err(Error(format!("{file}: {name} is not a table"))),
    }
}
