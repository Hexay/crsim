//! ReferenceSuite.writeExpectations: one case per line in key order, each on one line with a
//! space after every colon and comma.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use super::Outcome;

pub fn write_expectations(file: &Path, version: &str, results: &[(String, Outcome)]) -> std::io::Result<()> {
    let sorted: BTreeMap<&str, &Outcome> = results.iter().map(|(k, o)| (k.as_str(), o)).collect();
    let mut text = format!("{{\n \"content_version\": {},\n \"cases\": {{\n", Value::from(version));
    let last = sorted.len();
    for (i, (key, outcome)) in sorted.into_iter().enumerate() {
        let value = Value::Object((*outcome).clone());
        let end = if i + 1 < last { ",\n" } else { "\n" };
        text.push_str(&format!("  {}: {}{end}", Value::from(key), compact(&value)));
    }
    text.push_str(" }\n}\n");
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(file, text)
}

/// A value on one line, with a space after each colon and comma.
pub fn compact(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let fields: Vec<String> =
                map.iter().map(|(k, v)| format!("{}: {}", Value::from(k.as_str()), compact(v))).collect();
            format!("{{{}}}", fields.join(", "))
        }
        Value::Array(items) => {
            format!("[{}]", items.iter().map(compact).collect::<Vec<_>>().join(", "))
        }
        other => other.to_string(),
    }
}
