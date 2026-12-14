//! The run's trace against the reference's under the v1 schema, with no tolerance: every line must
//! be the reference's bytes. A differing line is a mismatch at its first differing field, or at
//! `$` when only its bytes differ (stricter than a JSON-equality judge, which would pass such a line).

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use super::{Outcome, invalid, sha256_hex};

const ZSTD: &str = "observations.jsonl.zst";
const DELTA_ZSTD: &str = "observations.delta.jsonl.zst";
const IDENTITY: [&str; 3] = ["schema", "scenario_sha256", "ticks"];
const UNOBSERVED: &str = "unobserved";

/// TraceReader.STANDARD: the one zstd trace of the folder; crsim reads no delta trace.
pub fn read_trace(folder: &Path) -> Result<Vec<u8>, String> {
    if folder.join(DELTA_ZSTD).exists() {
        return Err(format!("{DELTA_ZSTD} in {}: crsim reads no delta trace", folder.display()));
    }
    let path = folder.join(ZSTD);
    let packed = std::fs::read(&path).map_err(|e| format!("no trace file {}: {e}", path.display()))?;
    zstd::decode_all(packed.as_slice()).map_err(|e| format!("{ZSTD} is not zstd in {}: {e}", folder.display()))
}

fn lines(trace: &[u8]) -> Vec<&[u8]> {
    let mut lines: Vec<&[u8]> = trace.split(|&b| b == b'\n').collect();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines
}

pub fn compare(reference: &Value, reference_trace: &[u8], run_trace: &[u8]) -> Outcome {
    let ours = lines(run_trace);
    let theirs = lines(reference_trace);
    let common = ours.len().min(theirs.len());
    let mut delta: Option<(usize, String)> = None;
    for i in 0..common {
        if ours[i] == theirs[i] || unobserved(theirs[i]) {
            continue;
        }
        let (Ok(left), Ok(right)) =
            (serde_json::from_slice::<Value>(theirs[i]), serde_json::from_slice::<Value>(ours[i]))
        else {
            break;
        };
        let path = first_difference(&left, &right, "$").unwrap_or_else(|| "$".to_owned());
        delta = Some((i, path));
        break;
    }
    if let Err(e) = check_reference(reference, reference_trace, &theirs) {
        return invalid(e);
    }
    if let Some(key) = IDENTITY.iter().find(|k| reference.get(**k).is_none()) {
        return invalid(format!("no identity field {key}"));
    }
    if let Some((tick, path)) = delta {
        return mismatch(tick, path);
    }
    if ours.len() != theirs.len() {
        return mismatch(common, "$.observations.length".to_owned());
    }
    let mut result = Outcome::new();
    result.insert("outcome".into(), "diagnostic_match".into());
    result
}

/// A tick the recording's ring lost inside a held clock : `{"tick":k,
/// "unobserved":true}`, judged by nothing; the first observed line after it still is.
fn unobserved(line: &[u8]) -> bool {
    serde_json::from_slice::<Value>(line).is_ok_and(|row| {
        row.as_object().is_some_and(|o| o.len() == 2 && o.get(UNOBSERVED) == Some(&Value::Bool(true)))
    })
}

fn mismatch(tick: usize, path: String) -> Outcome {
    let mut result = Outcome::new();
    result.insert("outcome".into(), "mismatch".into());
    result.insert("first_divergent_tick".into(), tick.into());
    result.insert("path".into(), path.into());
    result
}

/// ReferenceComparison.read for the reference side under v1.
fn check_reference(reference: &Value, trace: &[u8], lines: &[&[u8]]) -> Result<(), String> {
    let side = "the reference";
    if reference.get("status").is_some_and(|s| s.as_str() != Some("completed")) {
        return Err(format!("{side} did not complete"));
    }
    if reference.get("trace_sha256").and_then(Value::as_str) != Some(sha256_hex(trace).as_str()) {
        return Err(format!("{side}: the trace digest does not match"));
    }
    let mut ticks_seen = Vec::with_capacity(lines.len());
    for line in lines {
        let row: Value = serde_json::from_slice(line).map_err(|e| format!("{side}: {e}"))?;
        ticks_seen.push(row.get("tick").and_then(Value::as_i64));
    }
    let Some(ticks) = reference.get("ticks").and_then(Value::as_i64) else {
        return Err(format!("{side}: no horizon"));
    };
    if ticks < 0 {
        return Err(format!("{side}: an invalid executed horizon"));
    }
    let count = lines.len() as i64;
    if reference.get("observations").and_then(Value::as_i64) != Some(count) || ticks + 1 != count {
        return Err(format!("{side}: a truncated observation stream"));
    }
    if ticks_seen.iter().enumerate().any(|(i, t)| *t != Some(i as i64)) {
        return Err(format!("{side}: non-contiguous observation ticks"));
    }
    Ok(())
}

/// The path of the first differing field, object fields in sorted order.
fn first_difference(a: &Value, b: &Value, path: &str) -> Option<String> {
    match (a, b) {
        (Value::Object(left), Value::Object(right)) => {
            let l: BTreeSet<&String> = left.keys().collect();
            let r: BTreeSet<&String> = right.keys().collect();
            if l != r {
                return Some(path.to_owned());
            }
            l.into_iter().find_map(|k| first_difference(&left[k], &right[k], &format!("{path}.{k}")))
        }
        (Value::Array(left), Value::Array(right)) => {
            if left.len() != right.len() {
                return Some(format!("{path}.length"));
            }
            (0..left.len()).find_map(|i| first_difference(&left[i], &right[i], &format!("{path}[{i}]")))
        }
        _ => (a != b).then(|| path.to_owned()),
    }
}
