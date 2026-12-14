//! The trace sink: sorted-key JSON lines, zstd when the path ends in `.zst`, and the SHA-256 of
//! the observation lines (each with its newline).

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

pub struct Sink {
    out: Box<dyn Write>,
    observations: Sha256,
    observation_count: usize,
}

impl Sink {
    pub fn create(path: &Path) -> std::io::Result<Self> {
        let file = BufWriter::with_capacity(1 << 20, File::create(path)?);
        let out: Box<dyn Write> = if path.extension().is_some_and(|e| e == "zst") {
            Box::new(zstd::stream::write::Encoder::new(file, 9)?.auto_finish())
        } else {
            Box::new(file)
        };
        Ok(Sink { out, observations: Sha256::new(), observation_count: 0 })
    }

    pub fn observation(&mut self, observation: Value) -> std::io::Result<()> {
        let line = sorted_line(observation);
        self.observations.update(line.as_bytes());
        self.observations.update(b"\n");
        self.observation_count += 1;
        writeln!(self.out, "{line}")
    }

    pub fn stream(&mut self, stream: &str, tick: i32, field: &str, payload: Value) -> std::io::Result<()> {
        let mut node = Map::new();
        node.insert("stream".into(), Value::String(stream.into()));
        node.insert("tick".into(), tick.into());
        node.insert(field.into(), payload);
        writeln!(self.out, "{}", sorted_line(Value::Object(node)))
    }

    pub fn observation_count(&self) -> usize {
        self.observation_count
    }

    pub fn observation_sha256(&self) -> String {
        let digest = self.observations.clone().finalize();
        digest.iter().map(|b| format!("{b:02x}")).collect()
    }

    pub fn finish(mut self) -> std::io::Result<()> {
        self.out.flush()
    }
}

/// Serializes with every object's keys sorted, at every depth.
pub fn sorted_line(mut value: Value) -> String {
    sort(&mut value);
    value.to_string()
}

fn sort(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.sort_keys();
            map.values_mut().for_each(sort);
        }
        Value::Array(items) => items.iter_mut().for_each(sort),
        _ => {}
    }
}
