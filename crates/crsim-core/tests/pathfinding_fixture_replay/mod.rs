//! Shared plumbing for the pathfinding fixture replays (under `<fixtures>/pathfinding`): line streaming,
//! field access and the equal/total tally.
#![allow(dead_code)]

use std::io::BufRead;

use serde_json::Value;

use crate::common;

const SHOWN_MISMATCHES: usize = 8;

/// Streams `pathfinding/<name>` line by line (route.jsonl is ~250 MB decompressed).
pub fn for_each_line(name: &str, mut visit: impl FnMut(Value)) {
    let path = common::fixtures().join("pathfinding").join(name);
    let file = std::fs::File::open(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let reader = std::io::BufReader::new(zstd::stream::read::Decoder::new(file).expect("zstd"));
    for line in reader.lines() {
        visit(serde_json::from_str(&line.expect("line")).expect("json line"));
    }
}

/// `manifest.json` `counts.<key>`.
pub fn manifest_count(key: &str) -> u64 {
    let m = common::read_json_path(&common::fixtures().join("pathfinding/manifest.json"));
    m["counts"][key]
        .as_u64()
        .unwrap_or_else(|| panic!("manifest counts.{key}"))
}

pub fn int(v: &Value, key: &str) -> i32 {
    common::int(&v[key]).unwrap_or_else(|| panic!("int field {key} in {v}"))
}

pub fn flag(v: &Value, key: &str) -> bool {
    v[key]
        .as_bool()
        .unwrap_or_else(|| panic!("bool field {key} in {v}"))
}

pub fn ints(v: &Value) -> Vec<i32> {
    v.as_array()
        .unwrap_or_else(|| panic!("int array, got {v}"))
        .iter()
        .map(|x| common::int(x).expect("int element"))
        .collect()
}

/// An id list that may be null.
pub fn id_list(v: &Value) -> Option<Vec<i32>> {
    (!v.is_null()).then(|| ints(v))
}

pub fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key]
        .as_str()
        .unwrap_or_else(|| panic!("string field {key} in {v}"))
}

/// Equal/total per kind, in first-seen order, and the first mismatches.
#[derive(Default)]
pub struct Tally {
    kinds: Vec<(String, u64, u64)>,
    mismatches: Vec<String>,
    differing: u64,
}

impl Tally {
    /// Counts one comparison; `detail` is only built for a mismatch.
    pub fn record(&mut self, kind: &str, equal: bool, detail: impl FnOnce() -> String) {
        let at = match self.kinds.iter().position(|(k, _, _)| k == kind) {
            Some(at) => at,
            None => {
                self.kinds.push((kind.to_string(), 0, 0));
                self.kinds.len() - 1
            }
        };
        let entry = &mut self.kinds[at];
        entry.2 += 1;
        if equal {
            entry.1 += 1;
        } else {
            self.differing += 1;
            if self.mismatches.len() < SHOWN_MISMATCHES {
                self.mismatches.push(detail());
            }
        }
    }

    pub fn total(&self) -> u64 {
        self.kinds.iter().map(|k| k.2).sum()
    }

    pub fn total_of(&self, kind: &str) -> u64 {
        self.kinds
            .iter()
            .find(|k| k.0 == kind)
            .map_or(0, |k| k.2)
    }

    /// Prints `<label>: N/M equal (kind a/b, ...)` and the first mismatches; fails on any.
    pub fn finish(&self, label: &str) {
        let total = self.total();
        let per_kind: Vec<String> = self
            .kinds
            .iter()
            .map(|(k, eq, n)| format!("{k} {eq}/{n}"))
            .collect();
        println!(
            "{label}: {}/{total} equal ({})",
            total - self.differing,
            per_kind.join(", ")
        );
        for m in &self.mismatches {
            println!("  MISMATCH {m}");
        }
        assert!(total > 0, "{label}: no cases replayed");
        assert_eq!(
            self.differing, 0,
            "{label}: {} of {total} differ",
            self.differing
        );
    }
}
