//! TOML files of the game's data, read as the client reads them: standard TOML plus a repeated
//! plain `[A]` header, whose bodies the client merges (TOML forbids the repeat).

use std::collections::{HashMap, HashSet};

use crate::value::{Map, Value};

/// The document of a TOML text, merging repeated plain headers only when it fails to read as is.
pub fn read(text: &str) -> Result<Map, String> {
    match parse(text) {
        Ok(m) => Ok(m),
        Err(e) => match merge_repeated_headers(text) {
            Some(merged) => parse(&merged),
            None => Err(e),
        },
    }
}

fn parse(text: &str) -> Result<Map, String> {
    let table: toml::Table = toml::from_str(text).map_err(|e| format!("not TOML: {e}"))?;
    Ok(table
        .into_iter()
        .map(|(k, v)| (k, Value::from_toml(v)))
        .collect())
}

/// The name of a plain `[A]` header line (not `[[A]]`), trimmed.
fn plain_header(line: &str) -> Option<&str> {
    let inner = line.trim_start().strip_prefix('[')?;
    let close = inner.find(']')?;
    let name = &inner[..close];
    let after = inner[close + 1..].trim_start();
    let name = name.trim();
    let ok =
        !name.is_empty() && !name.contains('[') && (after.is_empty() || after.starts_with('#'));
    ok.then_some(name)
}

fn is_header(line: &str) -> bool {
    line.trim_start().starts_with('[')
}

fn array_header(line: &str) -> Option<&str> {
    let inner = line.trim_start().strip_prefix("[[")?;
    let close = inner.find("]]")?;
    let name = inner[..close].trim();
    (!name.is_empty() && !name.contains('[') && !name.contains(']')).then_some(name)
}

struct Block<'a> {
    header: Option<&'a str>,
    name: Option<&'a str>,
    lines: Vec<&'a str>,
}

/// The text with every repeated plain header's body moved under its first occurrence, or None
/// when no plain header outside an array of tables repeats.
pub fn merge_repeated_headers(text: &str) -> Option<String> {
    let mut blocks = Vec::new();
    let mut current = Block {
        header: None,
        name: None,
        lines: Vec::new(),
    };
    for line in text.split('\n') {
        if is_header(line) {
            let next = Block {
                header: Some(line),
                name: plain_header(line),
                lines: Vec::new(),
            };
            blocks.push(std::mem::replace(&mut current, next));
        } else {
            current.lines.push(line);
        }
    }
    blocks.push(current);
    // a sub-table header after [[A]] belongs to that array element; repeating it is TOML
    let arrays: HashSet<&str> = blocks
        .iter()
        .filter_map(|b| b.header.and_then(array_header))
        .collect();
    let in_array = |name: &str| {
        arrays
            .iter()
            .any(|a| name == *a || name.strip_prefix(*a).is_some_and(|r| r.starts_with('.')))
    };
    let mut first: HashMap<&str, usize> = HashMap::new();
    let mut out: Vec<Block> = Vec::new();
    let mut repeats = false;
    for b in blocks {
        if let Some(name) = b.name.filter(|n| !in_array(n)) {
            if let Some(&at) = first.get(name) {
                out[at].lines.extend(b.lines);
                repeats = true;
                continue;
            }
            first.insert(name, out.len());
        }
        out.push(b);
    }
    if !repeats {
        return None;
    }
    let mut lines = Vec::new();
    for b in &out {
        lines.extend(b.header);
        lines.extend(b.lines.iter().copied());
    }
    Some(lines.join("\n"))
}

/// A parsed value as the client holds it: floats as float32, the string `scNull` as null.
pub fn client_values(v: Value) -> Value {
    match v {
        Value::Map(m) => Value::Map(client_map(m)),
        Value::List(l) => Value::List(l.into_iter().map(client_values).collect()),
        Value::Float(f) => Value::Float(f as f32 as f64),
        Value::Str(s) if s == "scNull" => Value::Null,
        v => v,
    }
}

pub fn client_map(m: Map) -> Map {
    m.into_iter().map(|(k, v)| (k, client_values(v))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_header_merges_bodies() {
        let text = "[A]\nx = 1\n[B]\ny = 2\n[A]\nz = 3\n";
        let doc = read(text).unwrap();
        let a = doc["A"].as_map().unwrap();
        assert_eq!(a.keys().collect::<Vec<_>>(), ["x", "z"]);
        assert_eq!(doc.keys().collect::<Vec<_>>(), ["A", "B"]);
    }

    #[test]
    fn array_sub_tables_are_left_alone() {
        assert!(merge_repeated_headers("[[T]]\n[T.s]\na=1\n[[T]]\n[T.s]\na=2\n").is_none());
        assert_eq!(
            read("[[T]]\n[T.s]\na=1\n[[T]]\n[T.s]\na=2\n").unwrap()["T"].as_map(),
            None
        );
    }

    #[test]
    fn a_key_set_twice_is_still_refused() {
        assert!(read("[A]\nx = 1\n[A]\nx = 2\n").is_err());
    }

    #[test]
    fn client_values_narrow_floats_and_nulls() {
        let doc = client_map(read("a = 0.1\nb = \"scNull\"\nc = [1.5]\n").unwrap());
        assert_eq!(doc["a"], Value::Float(0.1f32 as f64));
        assert_eq!(doc["b"], Value::Null);
        assert_eq!(doc["c"], Value::List(vec![Value::Float(1.5)]));
    }

    #[test]
    fn header_shapes() {
        assert_eq!(plain_header("  [ A.b ]  # c"), Some("A.b"));
        assert_eq!(plain_header("[[A]]"), None);
        assert_eq!(plain_header("[A] x"), None);
        assert_eq!(array_header(" [[ T ]]"), Some("T"));
    }
}
