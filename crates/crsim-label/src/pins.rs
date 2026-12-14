//! The ref-label gate: a case's labels against the reference labeller's, pinned as the sha256 of each
//! array's little-endian bytes, the row count and the counts.
//!
//! crsim-core models some battles the reference labeller refuses (clan war, timelines, faults it stops on). Where
//! it refused, a case is a beyond candidate when crsim's first N rows (N = the reference's rows; any refusal
//! message when N is 0) equal the reference's. It counts as `Beyond` only when the beyond pin lists it with the
//! same reason and N, and, when the reference stopped mid-battle, the battle is native-verified (diagnostic_match
//! in a reference expectations file); otherwise it is `Changed` until re-pinned (crsim-label ref --write-beyond).
//! The pin key `reference_rows` is that N.

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::labels::Labels;

fn sha_i32(values: &[i32]) -> String {
    let mut h = Sha256::new();
    update_i32(&mut h, values);
    hex(&h.finalize())
}

fn update_i32(h: &mut Sha256, values: &[i32]) {
    for v in values {
        h.update(v.to_le_bytes());
    }
}

fn sha_observations(labels: &Labels, rows: usize) -> String {
    let mut h = Sha256::new();
    labels
        .dense_parts(rows, |part| {
            update_i32(&mut h, part);
            Ok::<_, ()>(())
        })
        .expect("infallible");
    hex(&h.finalize())
}

fn sha_u8(values: &[u8]) -> String {
    hex(&Sha256::digest(values))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Each array's digest over the first `rows` rows, by the pin's names.
pub fn digests(labels: &Labels, rows: usize) -> [(&'static str, String); 6] {
    [
        ("observations", sha_observations(labels, rows)),
        ("masks", sha_u8(&labels.masks[..rows * labels.actions_len])),
        ("actions", sha_i32(&labels.actions[..rows])),
        ("ticks", sha_i32(&labels.ticks[..rows])),
        ("seats", sha_i32(&labels.seats[..rows])),
        ("flags", sha_i32(&labels.flags[..rows])),
    ]
}

pub enum Verdict {
    Same,
    /// The reference labeller refused (the reason) and crsim agrees on every row it wrote.
    Beyond(String),
    Changed(Vec<String>),
}

fn array_differences(pin: &Value, labels: &Labels, rows: usize) -> Vec<String> {
    digests(labels, rows)
        .into_iter()
        .filter(|(name, sha)| pin["sha256"][name].as_str() != Some(sha.as_str()))
        .map(|(name, _)| format!("{name} differ"))
        .collect()
}

/// What differs from the pin: the row count, the counts, then each array.
pub fn differences(pin: &Value, labels: &Labels) -> Vec<String> {
    let mut out = Vec::new();
    if pin["rows"].as_u64() != Some(labels.rows() as u64) {
        out.push(format!("rows {} against {}", labels.rows(), pin["rows"]));
    }
    let counts = labels.counts_json();
    if let Some(pinned) = pin["counts"].as_object() {
        for (name, want) in pinned {
            if counts.get(name) != Some(want) {
                out.push(format!("count {name} {} against {want}", counts.get(name).unwrap_or(&Value::Null)));
            }
        }
    }
    if out.is_empty() {
        out.extend(array_differences(pin, labels, labels.rows()));
    }
    out
}

/// The reference's refusal when crsim agrees on every row the reference wrote and goes on from there.
pub fn beyond_candidate<'a>(pin: &'a Value, labels: &Labels) -> Option<&'a str> {
    let ref_rows = pin["rows"].as_u64().unwrap_or(0) as usize;
    let reason = pin["counts"]["refusal"].as_str()?;
    (labels.rows() >= ref_rows && array_differences(pin, labels, ref_rows).is_empty()).then_some(reason)
}

/// The reference stopped inside the battle (a core fault at a tick), not at the scenario's translation.
pub fn mid_battle(reason: &str) -> bool {
    reason.contains(" at tick ")
}

/// The beyond pin's entry for a case: the reference's reason, its rows and the native verification.
pub fn beyond_entry(pin: &Value, native: Option<&str>) -> Value {
    serde_json::json!({"reason": pin["counts"]["refusal"], "reference_rows": pin["rows"], "native": native})
}

/// `beyond` is the case's entry in the beyond pin; `native` names where the battle is native-verified.
pub fn verdict(pin: &Value, beyond: Option<&Value>, native: Option<&str>, labels: &Labels) -> Verdict {
    let diffs = differences(pin, labels);
    if diffs.is_empty() {
        return Verdict::Same;
    }
    let Some(reason) = beyond_candidate(pin, labels) else {
        return Verdict::Changed(diffs);
    };
    let short = reason.split(':').take(2).collect::<Vec<_>>().join(":");
    match beyond {
        None => Verdict::Changed(vec![format!("newly beyond the reference labeller ({short}); re-pin with --write-beyond")]),
        Some(b) if b["reason"].as_str() != Some(reason) || b["reference_rows"] != pin["rows"] => Verdict::Changed(vec![
            format!("beyond the reference labeller unlike its pin: rows {} against {}", pin["rows"], b["reference_rows"]),
        ]),
        Some(_) if mid_battle(reason) && native.is_none() => {
            Verdict::Changed(vec![format!("beyond the reference labeller mid-battle ({short}) but not native-verified")])
        }
        Some(_) => Verdict::Beyond(short),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pin_of(labels: &Labels, refusal: Option<&str>) -> Value {
        let sha: serde_json::Map<String, Value> =
            digests(labels, labels.rows()).into_iter().map(|(k, v)| (k.to_owned(), json!(v))).collect();
        let mut counts = labels.counts_json();
        counts["refusal"] = json!(refusal);
        json!({"rows": labels.rows(), "counts": counts, "sha256": sha})
    }

    #[test]
    fn digests_are_of_little_endian_bytes() {
        let mut labels = Labels::new(5, 1, 1);
        labels.add(&[1], &[1], 0, 0, 0, 0);
        let d = digests(&labels, 1);
        assert_eq!(d[0].1, hex(&Sha256::digest(1i32.to_le_bytes())));
        assert_eq!(d[1].1, hex(&Sha256::digest([1u8])));
    }

    #[test]
    fn a_longer_run_past_a_reference_refusal_is_beyond_only_on_an_equal_prefix() {
        let mut short = Labels::new(5, 1, 1);
        short.add(&[1], &[1], 0, 0, 0, 0);
        let pin = pin_of(&short, Some("the battle core failed at tick 5: x"));
        let mut long = Labels::new(5, 1, 1);
        long.add(&[1], &[1], 0, 0, 0, 0);
        long.add(&[0, 2], &[1, 1], 1, 0, 5, 0);
        let entry = beyond_entry(&pin, Some("native"));
        assert!(matches!(verdict(&pin, Some(&entry), Some("native"), &long), Verdict::Beyond(_)));
        assert!(matches!(verdict(&pin, None, Some("native"), &long), Verdict::Changed(_)));
        assert!(matches!(verdict(&pin, Some(&entry), None, &long), Verdict::Changed(_)));
        let mut shrunk = entry.clone();
        shrunk["reference_rows"] = json!(2);
        assert!(matches!(verdict(&pin, Some(&shrunk), Some("native"), &long), Verdict::Changed(_)));
        let mut other = Labels::new(5, 1, 1);
        other.add(&[3], &[1], 0, 0, 0, 0);
        other.add(&[0, 2], &[1, 1], 1, 0, 5, 0);
        assert!(matches!(verdict(&pin, Some(&entry), Some("native"), &other), Verdict::Changed(_)));
        assert!(matches!(verdict(&pin_of(&long, None), None, None, &short), Verdict::Changed(_)));
    }
}
