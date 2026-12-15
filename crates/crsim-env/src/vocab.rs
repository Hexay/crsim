//! Every row name of the tables the battle reads its cards and entities from, numbered in sorted
//! order, and the buffs in a list of their own.

use std::collections::{BTreeSet, HashMap, HashSet};

use rustc_hash::FxBuildHasher;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crsim_tables::battle::data::game_tables::GameTables;

pub const TABLES: [&str; 9] = [
    "spells_characters",
    "spells_other",
    "spells_buildings",
    "spells_evolved",
    "spells_hero_form",
    "characters",
    "buildings",
    "projectiles",
    "area_effect_objects",
];
pub const BUFF_TABLE: &str = "character_buffs";
pub const DECK_TABLES: [&str; 3] = ["spells_characters", "spells_other", "spells_buildings"];

/// Names to ids, looked up on every observation and never iterated, so a fast hasher is safe.
type Ids = HashMap<String, i32, FxBuildHasher>;

#[derive(Debug)]
pub struct Vocabulary {
    names: Vec<String>,
    ids: Ids,
    deck_cards: HashSet<String>,
    data_version: String,
    content_sha: String,
    hash: String,
    buff_names: Vec<String>,
    buff_ids: Ids,
    buff_hash: String,
    max_elixir: i32,
}

impl Vocabulary {
    pub fn new(tables: &GameTables) -> Result<Self, String> {
        let present: HashSet<String> = tables.table_names().into_iter().collect();
        let mut sorted = BTreeSet::new();
        for table in TABLES.iter().filter(|t| present.contains(**t)) {
            for row in tables.table(table).map_err(|e| format!("{e:?}"))?.rows() {
                sorted.insert(row.name().to_owned());
            }
        }
        let mut deck_cards = HashSet::new();
        for table in DECK_TABLES {
            for row in tables.table(table).map_err(|e| format!("{e:?}"))?.rows() {
                deck_cards.insert(row.name().to_owned());
            }
        }
        let names: Vec<String> = sorted.into_iter().collect();
        let ids = numbered(&names);
        let mut buffs: BTreeSet<String> = tables.inline_buff_names().into_iter().collect();
        if present.contains(BUFF_TABLE) {
            for row in tables.table(BUFF_TABLE).map_err(|e| format!("{e:?}"))?.rows() {
                buffs.insert(row.name().to_owned());
            }
        }
        let buff_names: Vec<String> = buffs.into_iter().collect();
        let max_elixir = tables
            .table("globals")
            .map_err(|e| format!("{e:?}"))?
            .row("MAX_MANA")
            .map_err(|e| format!("{e:?}"))?
            .int_value("NumberValue")
            .map_err(|e| e.message().to_owned())?;
        Ok(Vocabulary {
            hash: hash(&names),
            ids,
            deck_cards,
            data_version: tables.version().to_owned(),
            content_sha: tables.content_sha().to_owned(),
            buff_ids: numbered(&buff_names),
            buff_hash: hash(&buff_names),
            names,
            buff_names,
            max_elixir,
        })
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    pub fn size(&self) -> usize {
        self.names.len()
    }

    pub fn data_version(&self) -> &str {
        &self.data_version
    }

    pub fn id(&self, name: &str) -> i32 {
        match self.ids.get(name) {
            Some(&id) => id,
            None => panic!("the tables have no row named {name}"),
        }
    }

    pub fn try_id(&self, name: &str) -> Option<i32> {
        self.ids.get(name).copied()
    }

    pub fn buff_names(&self) -> &[String] {
        &self.buff_names
    }

    pub fn buff_id(&self, name: &str) -> i32 {
        match self.buff_ids.get(name) {
            Some(&id) => id,
            None => panic!("the tables have no buff named {name}"),
        }
    }

    pub fn max_elixir(&self) -> i32 {
        self.max_elixir
    }

    pub fn is_deck_card(&self, name: &str) -> bool {
        self.deck_cards.contains(name)
    }

    /// `toNode()`: the vocabulary's object of the metadata, its keys in the schema's order.
    pub fn to_json(&self) -> Value {
        json!({
            "data_version": self.data_version,
            "content_sha": self.content_sha,
            "hash": self.hash,
            "names": self.names,
            "buff_hash": self.buff_hash,
            "buff_names": self.buff_names,
            "max_elixir": self.max_elixir,
        })
    }

    /// Refuses an export whose ids or buff list these tables would read differently.
    pub fn check_same(&self, exported: &Value) -> Result<(), String> {
        let node = exported.get("vocabulary").unwrap_or(exported);
        let version = node.get("data_version").and_then(Value::as_str).unwrap_or("");
        let Some(list) = node.get("names").and_then(Value::as_array) else {
            return Err("an exported vocabulary without its names".to_owned());
        };
        for (id, name) in list.iter().enumerate() {
            let name = name.as_str().map_or_else(|| name.to_string(), str::to_owned);
            match self.ids.get(&name) {
                Some(&own) if own as usize == id => {}
                own => {
                    let theirs = own.map_or("have no such row".to_owned(), |o| format!("number it {o}"));
                    return Err(format!(
                        "the exported vocabulary ({version}) numbers {name} {id}, these tables ({}) {theirs}: \
                         remap the ids by name",
                        self.data_version
                    ));
                }
            }
        }
        if list.len() != self.names.len() {
            return Err(format!(
                "the exported vocabulary has {} names, these tables {}: remap the ids by name",
                list.len(),
                self.names.len()
            ));
        }
        let buffs: Vec<String> = node
            .get("buff_names")
            .and_then(Value::as_array)
            .map(|b| b.iter().map(|v| v.as_str().unwrap_or_default().to_owned()).collect())
            .unwrap_or_default();
        if buffs != self.buff_names {
            return Err(format!(
                "the exported vocabulary ({version}) numbers its {} buffs otherwise than these tables' {}: \
                 remap the buff ids by name",
                buffs.len(),
                self.buff_names.len()
            ));
        }
        Ok(())
    }
}

fn numbered(names: &[String]) -> Ids {
    names.iter().enumerate().map(|(id, n)| (n.clone(), id as i32)).collect()
}

pub(crate) fn hash(names: &[String]) -> String {
    let mut digest = Sha256::new();
    for name in names {
        digest.update(name.as_bytes());
        digest.update(b"\n");
    }
    digest.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
