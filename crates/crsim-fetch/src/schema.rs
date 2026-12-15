//! What the game client's data loaders do with the game's files, for one client version: one
//! schema file per client version under `data/schema/`; its SHA-256 goes into `build.properties`.

use std::collections::HashSet;

use indexmap::{IndexMap, IndexSet};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::Error;

const FORMAT: u32 = 1;

const SCHEMAS: &[(&str, &[u8])] = &[
    ("16.402.17", include_bytes!("../data/schema/16.402.17.json")),
    ("16.635.1", include_bytes!("../data/schema/16.635.1.json")),
    (
        "17.456.261206",
        include_bytes!("../data/schema/17.456.261206.json"),
    ),
];

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum ExtLink {
    /// An EXT row is linked when made if its base exists, else when its base row is made.
    #[serde(rename = "at creation")]
    AtCreation,
    /// An EXT row is linked by a later non-EXT section of its base, or by the end-of-load pass.
    #[serde(rename = "deferred")]
    Deferred,
}

#[derive(Debug, Deserialize)]
pub struct Registration {
    pub kind: String,
    pub id: i64,
    pub files: Vec<String>,
}

impl Registration {
    pub fn table_key(&self) -> String {
        if self.kind == "table" || self.kind == "table without a file" {
            self.id.to_string()
        } else {
            format!("{}/{}", self.kind, self.id)
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct DataClass {
    pub parent: Option<String>,
    pub key: Option<String>,
    pub classtype: Option<String>,
    pub tables: Vec<i64>,
    pub refs: IndexMap<String, String>,
}

/// The asset database and its chaos-config step (client 16.x): a config asset lists data assets
/// whose `data_member` object holds sections keyed by type token, loaded after the manifest.
#[derive(Debug, Deserialize)]
pub struct AssetDatabase {
    pub file: String,
    pub chaos_config: String,
    pub config_class: String,
    pub config_list: String,
    pub data_class: String,
    pub data_member: String,
}

#[derive(Debug, Deserialize)]
pub struct Schema {
    format: u32,
    pub client_version: String,
    pub ext_link: ExtLink,
    pub type_tokens: IndexMap<String, i64>,
    pub registrations: Vec<Registration>,
    pub patch_targets: IndexMap<String, i64>,
    pub spell_tables: IndexSet<i64>,
    pub combined_characters: Vec<i64>,
    pub reference_tables: IndexMap<String, i64>,
    pub array_read_csv_columns: IndexMap<String, IndexSet<String>>,
    pub export_tables: IndexMap<String, String>,
    pub global_id_types: IndexMap<String, String>,
    pub table_classes: IndexMap<String, IndexSet<String>>,
    pub classes: IndexMap<String, DataClass>,
    pub loader_kinds: IndexMap<String, IndexMap<String, IndexMap<String, String>>>,
    #[serde(default)]
    pub asset_database: Option<AssetDatabase>,
    /// From client 17.456 the chaos content is in data files this manifest lists, loaded last.
    #[serde(default)]
    pub chaos_manifest: Option<String>,
    #[serde(skip)]
    pub digest: String,
}

/// The class an action reference names, besides the classes that declare the action table.
pub const ACTION_CLASS: &str = "logic.data.LogicActionData";

impl Schema {
    pub fn load(client_version: &str) -> Result<Schema, Error> {
        let (_, bytes) = SCHEMAS
            .iter()
            .find(|(v, _)| *v == client_version)
            .ok_or_else(|| {
                Error(format!(
                    "no client schema of client version {client_version}"
                ))
            })?;
        Schema::parse(bytes)
    }

    pub fn parse(bytes: &[u8]) -> Result<Schema, Error> {
        let mut schema: Schema =
            serde_json::from_slice(bytes).map_err(|e| Error(format!("client schema: {e}")))?;
        if schema.format != FORMAT {
            return Err(Error(format!(
                "client schema format {}; this reader reads format {FORMAT}",
                schema.format
            )));
        }
        schema.digest = hex(&Sha256::digest(bytes));
        Ok(schema)
    }

    pub fn token(&self, token: &str) -> Option<String> {
        self.type_tokens.get(token).map(|t| t.to_string())
    }

    pub fn action_table(&self) -> String {
        self.token("ACTION").unwrap_or_default()
    }

    /// The classes a reference to an action row names: the action class and every class that
    /// declares the action table.
    pub fn action_reference_classes(&self) -> HashSet<&str> {
        let action = self.type_tokens.get("ACTION").copied();
        let mut out: HashSet<&str> = HashSet::from([ACTION_CLASS]);
        for (name, c) in &self.classes {
            if action.is_some_and(|a| c.tables.contains(&a)) {
                out.insert(name);
            }
        }
        out
    }

    /// Every field of any class that names an action row.
    pub fn action_columns(&self) -> HashSet<String> {
        let classes = self.action_reference_classes();
        let mut out = HashSet::new();
        for c in self.classes.values() {
            for (field, target) in &c.refs {
                if classes.contains(target.as_str()) {
                    out.insert(field.clone());
                }
            }
        }
        out
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Python's `str.isdigit` for table keys: one or more decimal digits.
pub fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_schemas_load() {
        for (version, _) in SCHEMAS {
            let s = Schema::load(version).unwrap();
            assert_eq!(&s.client_version, version);
            assert_eq!(s.digest.len(), 64);
            assert!(s.type_tokens.contains_key("ACTION"));
        }
        assert!(Schema::load("1.0").is_err());
    }
}
