//! A folder of game tables of one data version: one file per table, plus the action graph.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde_json::{Map, Value};

use super::game_action::GameAction;
use super::game_row::GameRow;
use super::game_table::GameTable;
use crate::jnode::JNode;

/// The environment variable naming the folder.
pub const PROPERTY: &str = "CRSIM_GAME_TABLES";
pub const VERSION_FIELD: &str = "version";
pub const CONTENT_SHA_FIELD: &str = "content_sha";
const ACTIONS: &str = "actions.json";
/// The table a buff written inline stands beside, and is named by in its refusals.
const CHARACTER_BUFFS: &str = "character_buffs";
const INLINE_BUFF_CLASS: &str = "LogicCharacterBuffData";

/// A failed `checkState`: the tables break an invariant the loader relies on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateError(pub String);

impl fmt::Display for StateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StateError {}

/// A failed load: a `checkState` refusal, or an I/O error.
#[derive(Debug)]
pub enum LoadError {
    State(StateError),
    Io(String),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::State(e) => e.fmt(f),
            LoadError::Io(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for LoadError {}

fn check_state(ok: bool, message: impl FnOnce() -> String) -> Result<(), LoadError> {
    if ok {
        Ok(())
    } else {
        Err(LoadError::State(StateError(message())))
    }
}

pub struct GameTables {
    version: String,
    content_sha: String,
    tables: BTreeMap<String, GameTable>,
    actions: IndexMap<String, GameAction>,
    /// The buff rows written inline in a buff spawn row, by their Name, in the graph's order.
    inline_buffs: IndexMap<String, GameRow>,
}

impl GameTables {
    pub fn configured_directory() -> Option<PathBuf> {
        std::env::var(PROPERTY)
            .ok()
            .filter(|c| !c.trim().is_empty())
            .map(PathBuf::from)
    }

    pub fn load(folder: &Path) -> Result<GameTables, LoadError> {
        check_state(folder.is_dir(), || {
            format!(
                "no game tables at {} (set {PROPERTY} to a tables folder)",
                folder.display()
            )
        })?;
        let mut tables = BTreeMap::new();
        let mut actions = IndexMap::new();
        let mut header: Option<(String, String)> = None;
        for file in files(folder)? {
            let document = read(&file)?;
            let doc = JNode::new(&document);
            let file_version = doc.path(VERSION_FIELD).as_text();
            let (version, _) = header.get_or_insert_with(|| {
                (file_version.clone(), doc.path(CONTENT_SHA_FIELD).as_text())
            });
            let file_name = file
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            check_state(*version == file_version, || {
                format!("{file_name} is of version {file_version}, not {version}")
            })?;
            if file_name == ACTIONS {
                read_actions(doc, &mut actions);
            } else {
                let table = read_table(doc);
                tables.insert(table.name().to_owned(), table);
            }
        }
        let Some((version, content_sha)) = header else {
            return Err(LoadError::State(StateError(format!(
                "no game tables in {}",
                folder.display()
            ))));
        };
        let inline_buffs = inline_buffs(&actions)?;
        Ok(GameTables {
            version,
            content_sha,
            tables,
            actions,
            inline_buffs,
        })
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn content_sha(&self) -> &str {
        &self.content_sha
    }

    pub fn table_names(&self) -> Vec<String> {
        self.tables.keys().cloned().collect()
    }

    pub fn table(&self, name: &str) -> Result<&GameTable, StateError> {
        self.tables.get(name).ok_or_else(|| {
            StateError(format!(
                "the game tables of {} have no {}",
                self.version, name
            ))
        })
    }

    pub fn action_names(&self) -> Vec<String> {
        self.actions.keys().cloned().collect()
    }

    pub fn inline_buff(&self, name: &str) -> Option<&GameRow> {
        self.inline_buffs.get(name)
    }

    pub fn inline_buff_names(&self) -> Vec<String> {
        self.inline_buffs.keys().cloned().collect()
    }

    pub fn action(&self, name: &str) -> Result<&GameAction, StateError> {
        self.actions.get(name).ok_or_else(|| {
            StateError(format!(
                "the game tables of {} have no action {}",
                self.version, name
            ))
        })
    }
}

/// The folder's `*.json` files in `Path.sorted()` order, which is byte order for one folder.
fn files(folder: &Path) -> Result<Vec<PathBuf>, LoadError> {
    let failed = || LoadError::Io(format!("Failed to list {}", folder.display()));
    let mut out = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(|_| failed())? {
        let path = entry.map_err(|_| failed())?.path();
        if path
            .file_name()
            .is_some_and(|n| n.as_encoded_bytes().ends_with(b".json"))
        {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

fn read(file: &Path) -> Result<Value, LoadError> {
    let failed = || LoadError::Io(format!("Failed to read {}", file.display()));
    let bytes = std::fs::read(file).map_err(|_| failed())?;
    serde_json::from_slice(&bytes).map_err(|_| failed())
}

fn object_of(node: JNode<'_>) -> Map<String, Value> {
    node.fields()
        .map(|(k, v)| (k.to_owned(), v.0.cloned().unwrap_or(Value::Null)))
        .collect()
}

fn read_table(document: JNode<'_>) -> GameTable {
    let table_name = document.path("table").as_text();
    let mut rows = IndexMap::new();
    for (key, row) in document.path("rows").fields() {
        let class_name = row.path("class");
        let class_name = if class_name.is_null() || class_name.is_missing_node() {
            None
        } else {
            Some(class_name.as_text())
        };
        let global_id = row.get("global_id").map(JNode::as_int);
        let built = GameRow::new(
            &table_name,
            key,
            row.path("index").as_int(),
            class_name.as_deref(),
            object_of(row.path("columns")),
            global_id,
        );
        rows.insert(key.to_owned(), built);
    }
    GameTable::new(
        table_name,
        document.path("id").as_text(),
        document.path(VERSION_FIELD).as_text(),
        document.path(CONTENT_SHA_FIELD).as_text(),
        rows,
    )
}

fn read_actions(document: JNode<'_>, actions: &mut IndexMap<String, GameAction>) {
    for (key, value) in document.path("actions").fields() {
        let action = GameAction::new(
            key.to_owned(),
            value.path("class").as_text(),
            value.path("ClassType").as_text(),
            value.path("fields").0.cloned(),
        );
        actions.insert(key.to_owned(), action);
    }
}

/// The SpawnData of every BuffType spawn action that is a table rather than a name, as a buff row
/// named by its Name, with index -1.
fn inline_buffs(
    actions: &IndexMap<String, GameAction>,
) -> Result<IndexMap<String, GameRow>, LoadError> {
    let mut rows = IndexMap::new();
    for action in actions.values() {
        let data = action.fields().path("SpawnData");
        if action.fields().path("SpawnType").as_text() != "BuffType" || !data.is_object() {
            continue;
        }
        let name = data.path("Name").as_text_or("");
        check_state(!name.is_empty(), || {
            format!("{} writes its buff inline with no Name", action.name)
        })?;
        let row = GameRow::new(
            CHARACTER_BUFFS,
            &name,
            -1,
            Some(INLINE_BUFF_CLASS),
            object_of(data),
            None,
        );
        rows.insert(name, row);
    }
    Ok(rows)
}
