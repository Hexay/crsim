//! Reads a smoke trace: JSONL, optionally zstd. A line without a `stream` key is a smoke observation
//! (stream `obs`, tick from its `tick`); every other line is `{"stream":..,"tick":..,..}`.
//! Lines are only scanned for their top-level `stream`; JSON parsing waits for `Lines::refine`, which
//! crsim-diff calls only on a line pair whose bytes differ (a malformed line is reported only there).

use serde_json::Value;
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

use crate::filter::Filter;

/// A dump line as read: its stream and bytes, not yet parsed.
pub struct Line {
    pub number: usize,
    pub stream: String,
    pub raw: String,
}

/// A parsed (and, through `Lines::refine`, filtered) line.
pub struct Parsed {
    pub number: usize,
    pub stream: String,
    pub tick: i64,
    pub raw: String,
    pub value: Value,
}

pub fn open(path: &Path) -> std::io::Result<Box<dyn BufRead>> {
    let file = File::open(path)?;
    let reader: Box<dyn Read> = if path.extension().is_some_and(|e| e == "zst") {
        Box::new(zstd::stream::read::Decoder::new(file)?)
    } else {
        Box::new(file)
    };
    Ok(Box::new(BufReader::with_capacity(1 << 20, reader)))
}

pub fn parse(number: usize, raw: String) -> Result<Parsed, String> {
    let value: Value =
        serde_json::from_str(&raw).map_err(|e| format!("line {number}: not JSON: {e}"))?;
    let stream = match value.get("stream") {
        Some(Value::String(s)) => s.clone(),
        Some(other) => return Err(format!("line {number}: stream is {other}")),
        None => "obs".to_string(),
    };
    let tick = value
        .get("tick")
        .and_then(Value::as_i64)
        .ok_or_else(|| format!("line {number}: no integer tick"))?;
    Ok(Parsed { number, stream, tick, raw, value })
}

/// The top-level `stream` string of a JSON object line without parsing it: `Some(None)` when the
/// object has no such key, `None` when the scan can't tell (escapes, a non-string value, malformed).
fn scan_stream(raw: &str) -> Option<Option<&str>> {
    let b = raw.as_bytes();
    let string_end = |start: usize| -> Option<usize> {
        let mut i = start;
        loop {
            match b.get(i)? {
                b'"' => return Some(i),
                b'\\' => i += 2,
                _ => i += 1,
            }
        }
    };
    let mut i = b.iter().position(|c| !c.is_ascii_whitespace())?;
    if b[i] != b'{' {
        return None;
    }
    let (mut depth, mut expect_key) = (1usize, true);
    i += 1;
    while depth > 0 {
        match *b.get(i)? {
            b'"' => {
                let end = string_end(i + 1)?;
                if depth == 1 && expect_key {
                    let key = &raw[i + 1..end];
                    if key.contains('\\') {
                        return None;
                    }
                    if key == "stream" {
                        let rest = raw[end + 1..].trim_start().strip_prefix(':')?.trim_start();
                        let value = rest.strip_prefix('"')?;
                        let close = value.find('"')?;
                        return (!value[..close].contains('\\')).then(|| Some(&value[..close]));
                    }
                    expect_key = false;
                }
                i = end + 1;
            }
            b'{' | b'[' => {
                depth += 1;
                i += 1;
            }
            b'}' | b']' => {
                depth -= 1;
                i += 1;
            }
            b',' => {
                expect_key = depth == 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    Some(None)
}

/// The lines of one dump whose stream passes `keep`, in file order.
pub struct Lines {
    inner: std::io::Lines<Box<dyn BufRead>>,
    number: usize,
    keep: Option<Vec<String>>,
    filter: Filter,
}

impl Lines {
    pub fn new(path: &Path, keep: Option<Vec<String>>) -> std::io::Result<Self> {
        Ok(Lines { inner: open(path)?.lines(), number: 0, keep, filter: Filter::default() })
    }

    pub fn with_filter(mut self, filter: Filter) -> Self {
        self.filter = filter;
        self
    }

    /// Parses `line` and applies this dump's filter. Equal raw lines refine to equal lines.
    pub fn refine(&self, line: Line) -> Result<Parsed, String> {
        Ok(self.filter.apply(parse(line.number, line.raw)?))
    }
}

impl Iterator for Lines {
    type Item = Result<Line, String>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let raw = match self.inner.next()? {
                Ok(raw) => raw,
                Err(e) => return Some(Err(format!("line {}: {e}", self.number + 1))),
            };
            self.number += 1;
            let stream = match scan_stream(&raw) {
                Some(found) => found.unwrap_or("obs").to_string(),
                None => match parse(self.number, raw.clone()) {
                    Ok(parsed) => parsed.stream,
                    Err(e) => return Some(Err(e)),
                },
            };
            if self.keep.as_ref().is_none_or(|k| k.contains(&stream)) {
                return Some(Ok(Line { number: self.number, stream, raw }));
            }
        }
    }
}
