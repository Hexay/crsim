//! The net vocabulary: one pinned numbering of the row and buff names of every table version a policy net
//! reads, so an embedding row means the same card whichever tables labelled or observed it. `Vocabulary`
//! keeps numbering each table set its own way; `IdMap` rewrites its ids into these at the obs/label boundary.
//!
//! Versioning: version 1 is the sorted union of its sources' names. A later version keeps every earlier name
//! at its id and appends the new ones (sorted among themselves): never renumber, or trained nets break.
//! Regenerate with `crsim-netvocab` (src/bin/crsim-netvocab.rs); the file is `data/net_vocab.json`.

mod id_map;

use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

use serde_json::{Value, json};

use crate::vocab::{self, Vocabulary};

pub use id_map::IdMap;

pub const PINNED_JSON: &str = include_str!("../data/net_vocab.json");

#[derive(Debug)]
pub struct NetVocab {
    version: i64,
    names: Vec<String>,
    buff_names: Vec<String>,
    ids: HashMap<String, i32>,
    buff_ids: HashMap<String, i32>,
    hash: String,
    buff_hash: String,
    sources: Vec<Value>,
}

impl NetVocab {
    /// The checked-in net vocabulary (`data/net_vocab.json`).
    pub fn pinned() -> &'static NetVocab {
        static PINNED: OnceLock<NetVocab> = OnceLock::new();
        PINNED.get_or_init(|| {
            let doc: Value = serde_json::from_str(PINNED_JSON).expect("data/net_vocab.json is JSON");
            NetVocab::from_json(&doc).unwrap_or_else(|e| panic!("data/net_vocab.json: {e}"))
        })
    }

    /// Reads a net vocabulary file, refusing one whose hashes don't match its lists.
    pub fn from_json(doc: &Value) -> Result<Self, String> {
        let list = |key: &str| -> Result<Vec<String>, String> {
            doc.get(key)
                .and_then(Value::as_array)
                .ok_or(format!("no {key}"))?
                .iter()
                .map(|v| v.as_str().map(str::to_owned).ok_or(format!("a non-string in {key}")))
                .collect()
        };
        let (names, buff_names) = (list("names")?, list("buff_names")?);
        let net = NetVocab::with(doc["version"].as_i64().unwrap_or(0), names, buff_names,
                                 doc["sources"].as_array().cloned().unwrap_or_default())?;
        for (key, own) in [("hash", &net.hash), ("buff_hash", &net.buff_hash)] {
            if doc[key].as_str() != Some(own.as_str()) {
                return Err(format!("{key} {} is not its list's {own}", doc[key]));
            }
        }
        Ok(net)
    }

    /// `previous`'s names at their ids, then the sources' names it lacks, sorted; version 1 without one.
    pub fn build(previous: Option<&NetVocab>, sources: &[&Vocabulary]) -> Result<Self, String> {
        let extend = |old: &[String], new: &mut dyn Iterator<Item = &String>| {
            let have: BTreeSet<&String> = old.iter().collect();
            let added: BTreeSet<String> = new.filter(|n| !have.contains(n)).cloned().collect();
            old.iter().cloned().chain(added).collect::<Vec<_>>()
        };
        let (old_names, old_buffs) = previous.map_or((&[][..], &[][..]), |p| (&p.names[..], &p.buff_names[..]));
        let names = extend(old_names, &mut sources.iter().flat_map(|v| v.names()));
        let buffs = extend(old_buffs, &mut sources.iter().flat_map(|v| v.buff_names()));
        let mut described: Vec<Value> = previous.map(|p| p.sources.clone()).unwrap_or_default();
        described.extend(sources.iter().map(|v| {
            let own = v.to_json();
            json!({"data_version": own["data_version"], "content_sha": own["content_sha"], "hash": own["hash"],
                   "buff_hash": own["buff_hash"], "names": v.size(), "buffs": v.buff_names().len()})
        }));
        NetVocab::with(previous.map_or(1, |p| p.version + 1), names, buffs, described)
    }

    fn with(version: i64, names: Vec<String>, buff_names: Vec<String>, sources: Vec<Value>) -> Result<Self, String> {
        let numbered = |list: &[String]| -> Result<HashMap<String, i32>, String> {
            let map: HashMap<String, i32> = list.iter().enumerate().map(|(i, n)| (n.clone(), i as i32)).collect();
            if map.len() == list.len() { Ok(map) } else { Err("a name listed twice".to_owned()) }
        };
        Ok(NetVocab {
            version,
            ids: numbered(&names)?,
            buff_ids: numbered(&buff_names)?,
            hash: vocab::hash(&names),
            buff_hash: vocab::hash(&buff_names),
            names,
            buff_names,
            sources,
        })
    }

    pub fn version(&self) -> i64 {
        self.version
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    pub fn buff_names(&self) -> &[String] {
        &self.buff_names
    }

    pub fn hash(&self) -> &str {
        &self.hash
    }

    pub fn try_id(&self, name: &str) -> Option<i32> {
        self.ids.get(name).copied()
    }

    /// The pinned file's contents.
    pub fn to_json(&self) -> Value {
        json!({
            "version": self.version,
            "rule": "ids never change: a later version appends names (crsim-env src/net_vocab.rs)",
            "hash": self.hash,
            "buff_hash": self.buff_hash,
            "sources": self.sources,
            "names": self.names,
            "buff_names": self.buff_names,
        })
    }

    /// `table`'s ids to these; refuses tables with a name this version lacks (build the next version).
    pub fn map(&self, table: &Vocabulary) -> Result<IdMap, String> {
        let look = |list: &[String], ids: &HashMap<String, i32>, what: &str| -> Result<Vec<i32>, String> {
            list.iter()
                .map(|n| ids.get(n).copied().ok_or_else(|| {
                    format!("net vocabulary v{} has no {what} {n} of tables {}: append it (crsim-netvocab --extend)",
                            self.version, table.data_version())
                }))
                .collect()
        };
        Ok(IdMap::new(look(table.names(), &self.ids, "row")?, look(table.buff_names(), &self.buff_ids, "buff")?))
    }

    /// `map` that defers a missing name to the observation meeting it (`IdMap::try_seats`): a data update
    /// adding mode-only rows leaves this version valid for the battles that never meet them.
    pub fn map_lenient(&self, table: &Vocabulary) -> IdMap {
        let look = |list: &[String], ids: &HashMap<String, i32>| list.iter().map(|n| ids.get(n).copied()).collect();
        let names = |buff: bool| if buff { table.buff_names() } else { table.names() };
        IdMap::lenient(look(table.names(), &self.ids), look(table.buff_names(), &self.buff_ids), |buff, id| {
            format!("net vocabulary v{} has no {} {} of tables {}", self.version, if buff { "buff" } else { "row" },
                    names(buff)[id], table.data_version())
        })
    }

    /// `map_lenient` reading a missing name as unknown (`IdMap::as_unknown`): live inference with this version.
    pub fn map_unknown(&self, table: &Vocabulary) -> IdMap {
        self.map_lenient(table).as_unknown()
    }

    /// The metadata's `vocabulary` node for rows remapped from `table`: the net's names and hashes, the
    /// tables' version and rules, and `net_version`.
    pub fn vocabulary_json(&self, table: &Vocabulary) -> Value {
        let own = table.to_json();
        json!({
            "data_version": own["data_version"],
            "content_sha": own["content_sha"],
            "hash": self.hash,
            "names": self.names,
            "buff_hash": self.buff_hash,
            "buff_names": self.buff_names,
            "max_elixir": own["max_elixir"],
            "net_version": self.version,
        })
    }
}
