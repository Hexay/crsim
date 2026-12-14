//! First difference between two dumps: tick, stream and JSON path.

use crate::dump::{Lines, Parsed};
use serde_json::Value;

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Identical { lines: usize },
    Differs(Difference),
}

#[derive(Debug, PartialEq)]
pub struct Difference {
    pub tick: i64,
    pub stream: String,
    pub path: String,
    pub left: String,
    pub right: String,
    pub left_line: usize,
    pub right_line: usize,
}

/// Lockstep over both dumps; the first line pair that differs in bytes after filtering is the
/// difference. Equal raw bytes filter to equal lines, so only a raw-differing pair is parsed.
pub fn first_difference(mut left: Lines, mut right: Lines) -> Result<Outcome, String> {
    let mut lines = 0;
    loop {
        match (left.next().transpose()?, right.next().transpose()?) {
            (None, None) => return Ok(Outcome::Identical { lines }),
            (Some(l), None) => return Ok(Outcome::Differs(ended(&left.refine(l)?, true))),
            (None, Some(r)) => return Ok(Outcome::Differs(ended(&right.refine(r)?, false))),
            (Some(l), Some(r)) => {
                lines += 1;
                if l.raw == r.raw || unobserved(&l.raw) || unobserved(&r.raw) {
                    continue;
                }
                let (l, r) = (left.refine(l)?, right.refine(r)?);
                if l.raw != r.raw {
                    return Ok(Outcome::Differs(compare(&l, &r)));
                }
            }
        }
    }
}

/// A tick a native's ring lost (see `suite::compare::unobserved`): nothing to judge against.
fn unobserved(raw: &str) -> bool {
    raw.contains("\"unobserved\":true")
        && serde_json::from_str::<Value>(raw).is_ok_and(|v| v.as_object().is_some_and(|o| o.len() == 2))
}

/// One dump ended while the other still holds `line`; `on_left` says which side holds it.
fn ended(line: &Parsed, on_left: bool) -> Difference {
    let present = format!("{} line", line.stream);
    let gone = "<end of dump>".to_string();
    let (l, r) = if on_left { (present, gone) } else { (gone, present) };
    Difference {
        tick: line.tick,
        stream: line.stream.clone(),
        path: "$".into(),
        left: l,
        right: r,
        left_line: line.number,
        right_line: line.number,
    }
}

fn compare(l: &Parsed, r: &Parsed) -> Difference {
    let (stream, tick, path, lv, rv) = if l.stream != r.stream || l.tick != r.tick {
        let lv = format!("{}@{}", l.stream, l.tick);
        let rv = format!("{}@{}", r.stream, r.tick);
        (l.stream.clone(), l.tick.min(r.tick), "<line order>".to_string(), lv, rv)
    } else {
        match value_path(&l.value, &r.value, "$".into()) {
            Some((path, lv, rv)) => (l.stream.clone(), l.tick, path, lv, rv),
            // Same JSON, different bytes: key order, spacing or number spelling.
            None => (l.stream.clone(), l.tick, "<bytes>".into(), l.raw.clone(), r.raw.clone()),
        }
    };
    Difference { tick, stream, path, left: lv, right: rv, left_line: l.number, right_line: r.number }
}

/// The path of the first differing leaf, objects in the left side's key order then right-only keys.
pub fn value_path(l: &Value, r: &Value, path: String) -> Option<(String, String, String)> {
    match (l, r) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, av) in a {
                let sub = format!("{path}.{k}");
                match b.get(k) {
                    Some(bv) => {
                        if let Some(found) = value_path(av, bv, sub) {
                            return Some(found);
                        }
                    }
                    None => return Some((sub, short(av), "<absent>".into())),
                }
            }
            b.iter()
                .find(|(k, _)| !a.contains_key(*k))
                .map(|(k, bv)| (format!("{path}.{k}"), "<absent>".into(), short(bv)))
        }
        (Value::Array(a), Value::Array(b)) => {
            for (i, (av, bv)) in a.iter().zip(b).enumerate() {
                if let Some(found) = value_path(av, bv, format!("{path}[{i}]{}", id_of(av))) {
                    return Some(found);
                }
            }
            (a.len() != b.len()).then(|| {
                (format!("{path}.length"), a.len().to_string(), b.len().to_string())
            })
        }
        _ if l == r => None,
        _ => Some((path, short(l), short(r))),
    }
}

fn id_of(v: &Value) -> String {
    v.get("id").map(|id| format!("{{id={id}}}")).unwrap_or_default()
}

fn short(v: &Value) -> String {
    let text = v.to_string();
    if text.len() <= 200 { text } else { format!("{}...", &text[..text.floor_char_boundary(200)]) }
}
