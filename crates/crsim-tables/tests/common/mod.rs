//! Line builders for the recorded reference fixtures (`$CRSIM_DATA/crsim-fixtures/16.635.8`, or
//! `CRSIM_FIXTURES`); a test whose fixtures or tables are missing is skipped.
#![allow(dead_code)]

use std::io::BufRead;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

use crsim_tables::battle::data::game_row::{GameRow, is_whole, shape};
use crsim_tables::{JNode, Refusal};
use serde_json::{Value, json};

/// Silences the panics `outcome` catches on purpose (an `IllegalState` line), keeping others.
pub fn quiet_expected_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let text = info.to_string();
            if !(text.contains("carries no global id") || text.contains("does not track its reads"))
            {
                previous(info);
            }
        }));
    });
}

/// The data folder: `CRSIM_DATA`, else `data` beside the workspace.
pub fn data_dir() -> PathBuf {
    std::env::var_os("CRSIM_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../data"))
}

/// `path` when it exists, else None after printing why the test is skipped.
pub fn present(path: PathBuf, what: &str) -> Option<PathBuf> {
    if path.exists() {
        Some(path)
    } else {
        eprintln!("skipped: no {what} at {}", path.display());
        None
    }
}

pub fn fixture(name: &str) -> Option<PathBuf> {
    let dir = std::env::var_os("CRSIM_FIXTURES")
        .map(PathBuf::from)
        .unwrap_or_else(|| data_dir().join("crsim-fixtures/16.635.8"));
    present(dir.join(name), "fixture")
}

pub fn tables_dir() -> Option<PathBuf> {
    let dir = std::env::var_os("CRSIM_TABLES")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".crsim/tables/16.635.8")
        });
    present(dir, "game tables")
}

pub fn read_json(name: &str) -> Option<Value> {
    let path = fixture(name)?;
    Some(serde_json::from_slice(&std::fs::read(path).expect("fixture")).expect("json"))
}

pub fn read_lines(name: &str) -> Option<Vec<Value>> {
    let file = std::fs::File::open(fixture(name)?).expect("fixture");
    let reader = std::io::BufReader::new(zstd::stream::read::Decoder::new(file).expect("zstd"));
    Some(
        reader
            .lines()
            .map(|l| serde_json::from_str(&l.expect("line")).expect("json line"))
            .collect(),
    )
}

/// The first JSON path where two values differ.
pub fn first_diff(want: &Value, rust: &Value, path: &str) -> Option<String> {
    match (want, rust) {
        (Value::Array(a), Value::Array(b)) => {
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                if let Some(d) = first_diff(x, y, &format!("{path}[{i}]")) {
                    return Some(d);
                }
            }
            (a.len() != b.len())
                .then(|| format!("{path}: want len {} rust len {}", a.len(), b.len()))
        }
        (Value::Object(a), Value::Object(b)) => {
            for (k, x) in a {
                match b.get(k) {
                    Some(y) => {
                        if let Some(d) = first_diff(x, y, &format!("{path}.{k}")) {
                            return Some(d);
                        }
                    }
                    None => return Some(format!("{path}.{k}: missing in rust")),
                }
            }
            (a.len() != b.len())
                .then(|| format!("{path}: want keys {} rust keys {}", a.len(), b.len()))
        }
        _ => (want != rust).then(|| format!("{path}: want {want} rust {rust}")),
    }
}

pub fn double_bits(d: f64) -> i64 {
    if d.is_nan() {
        0x7ff8_0000_0000_0000
    } else {
        d.to_bits() as i64
    }
}

pub fn flags(v: JNode<'_>) -> i64 {
    let bits = [
        v.is_number(),
        v.is_integral_number(),
        v.is_int(),
        v.is_long(),
        v.is_textual(),
        v.is_boolean(),
        v.is_null(),
        v.is_missing_node(),
        v.is_container_node(),
        v.is_value_node(),
        v.is_object(),
        v.is_array(),
        v.is_empty(),
        v.is_floating_point_number(),
        v.is_double(),
        v.is_big_integer(),
    ];
    bits.iter()
        .enumerate()
        .filter(|(_, b)| **b)
        .map(|(i, _)| 1 << i)
        .sum()
}

pub fn probe(v: JNode<'_>) -> Value {
    let children = if v.is_array() {
        Value::Array(v.elements().map(probe).collect())
    } else if v.is_object() {
        Value::Array(v.fields().map(|(k, c)| json!([k, probe(c)])).collect())
    } else {
        Value::Null
    };
    json!([
        v.node_type(),
        v.as_text(),
        v.as_int(),
        v.as_long(),
        v.as_boolean(),
        double_bits(v.as_double()),
        v.int_value(),
        v.long_value(),
        v.can_convert_to_int(),
        v.can_convert_to_long(),
        is_whole(v),
        flags(v),
        v.size(),
        children
    ])
}

pub fn extra(v: JNode<'_>) -> Value {
    let kind = |n: Option<JNode<'_>>| n.map_or("absent", JNode::node_type);
    json!([
        v.as_text_or("<d>"),
        v.as_int_or(-7),
        v.as_long_or(-7),
        v.as_boolean_or(true),
        double_bits(v.as_double_or(-7.5)),
        double_bits(v.double_value()),
        v.text_value(),
        v.boolean_value(),
        v.has("a"),
        v.has_non_null("a"),
        v.has_index(0),
        kind(v.get("a")),
        kind(v.get_index(0)),
        v.path("a").node_type(),
        v.path_index(0).node_type(),
        shape(v)
    ])
}

/// The answer, or `{"e": "<error kind>: message"}` as the fixtures record a failure.
pub fn outcome<T: Into<Value>>(f: impl FnOnce() -> Result<T, Refusal>) -> Value {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(v)) => v.into(),
        Ok(Err(r)) => json!({"e": format!("UnsupportedOperation: {r}")}),
        Err(panic) => {
            let message = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                .unwrap_or_default();
            json!({"e": format!("IllegalState: {message}")})
        }
    }
}

pub fn raw(v: Option<JNode<'_>>) -> Value {
    v.and_then(|n| n.0.cloned()).unwrap_or(Value::Null)
}

pub fn row_line(table: &str, row: &GameRow) -> Value {
    let columns: Vec<Value> = row
        .columns()
        .iter()
        .map(|(k, v)| json!([k, probe(JNode::new(v)), readers(row, k)]))
        .collect();
    let tracking = row.tracking();
    if let Some(first) = row.columns().keys().next() {
        let _ = tracking.int_value(first);
    }
    tracking.has("__absent__");
    tracking.value("__absent2__");
    json!({
        "table": table,
        "row": row.name(),
        "index": row.index(),
        "class": row.class_name(),
        "globalId": outcome(|| Ok::<_, Refusal>(row.global_id())),
        "set": outcome(|| Ok::<_, Refusal>(row.set_columns())),
        "columns": columns,
        "read": outcome(|| Ok::<_, Refusal>(tracking.read().into_iter().collect::<Vec<_>>())),
    })
}

pub fn readers(row: &GameRow, column: &str) -> Value {
    let value = row.columns().get(column).map(JNode::new);
    let mut inner = Vec::new();
    match value {
        Some(v) if v.is_array() => {
            for e in v.elements() {
                inner.push(json!([
                    outcome(|| row.int_element(column, e)),
                    outcome(|| row.bool_element(column, e)),
                    outcome(|| row.text_element(column, e)),
                    outcome(|| row.table_element(column, e).map(JNode::size)),
                ]));
            }
        }
        Some(v) if v.is_object() => {
            for f in v.field_names().chain(["__absent__"]) {
                inner.push(json!([
                    f,
                    outcome(|| row.int_field(column, v, f, 99)),
                    outcome(|| row.bool_field(column, v, f, true)),
                    outcome(|| row.text_field(column, v, f)),
                ]));
            }
        }
        _ => {}
    }
    json!([
        row.has(column),
        raw(row.value(column)),
        outcome(|| row.int_value(column)),
        outcome(|| row.bool(column)),
        outcome(|| row.string(column)),
        outcome(|| row.strings(column)),
        outcome(|| row.ints(column)),
        inner
    ])
}
