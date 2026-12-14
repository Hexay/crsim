//! A replay's labels on disk: `<id>.lbl.zst`, one zstd stream of a magic line, a JSON header line and raw
//! little-endian arrays. The header holds the source replay id, `rows`,
//! `seat_ints`, `actions`, `counts` (counts_json) and the drive, if any. The magic names the layout:
//!
//! - `CRLBL1\n` (format 1, dense): observations i32[rows × seat_ints], masks u8[rows × actions], then actions,
//!   ticks, seats, flags i32[rows].
//! - `CRLBL2\n` (format 2, ragged): the header adds `format` 2, `header_ints`, `entity_ints` and `entity_rows`;
//!   an observation is its `header_ints` header then `(seat_ints - header_ints) / entity_ints` entity rows, and
//!   only each observation's entity rows up to its last non-zero one are stored. Arrays: entity_counts
//!   i32[rows] (the entity rows stored per observation), headers i32[rows × header_ints], entities
//!   i32[entity_rows × entity_ints] (each observation's stored rows in order), then masks, actions, ticks,
//!   seats, flags as in format 1. Decoding zero-fills the rows not stored.
//!
//! A file is written under a temporary name and renamed into place, so a crash never leaves a partial
//! `.lbl.zst`; there is no fsync per file.

use std::io::Write;
use std::path::Path;

use serde_json::{Value, json};

use crate::labels::Labels;

pub const MAGIC: &[u8] = b"CRLBL1\n";
pub const MAGIC_RAGGED: &[u8] = b"CRLBL2\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Dense,
    Ragged,
}

impl Format {
    pub fn parse(v: &str) -> Result<Format, String> {
        match v {
            "1" => Ok(Format::Dense),
            "2" => Ok(Format::Ragged),
            _ => Err(format!("--format 1|2, not {v}")),
        }
    }
}

pub fn write(path: &Path, source: &str, labels: &Labels, drive: Option<&Value>, format: Format) -> std::io::Result<()> {
    let mut header = json!({
        "source": source, "rows": labels.rows(), "seat_ints": labels.seat_ints, "actions": labels.actions_len,
        "counts": labels.counts_json(), "drive": drive,
    });
    let tmp = path.with_extension("zst.tmp");
    let mut out = zstd::Encoder::new(std::fs::File::create(&tmp)?, 3)?;
    match format {
        Format::Dense => {
            write_head(&mut out, MAGIC, &header)?;
            labels.dense_parts(labels.rows(), |part| write_i32(&mut out, part))?;
        }
        Format::Ragged => {
            let stored = stored_counts(labels);
            let fields = header.as_object_mut().expect("an object");
            fields.insert("format".into(), json!(2));
            fields.insert("header_ints".into(), json!(labels.layout.header_ints));
            fields.insert("entity_ints".into(), json!(labels.layout.entity_ints));
            fields.insert("entity_rows".into(), json!(stored.iter().map(|c| i64::from(*c)).sum::<i64>()));
            write_head(&mut out, MAGIC_RAGGED, &header)?;
            write_ragged(&mut out, labels, &stored)?;
        }
    }
    out.write_all(&labels.masks)?;
    for array in [&labels.actions, &labels.ticks, &labels.seats, &labels.flags] {
        write_i32(&mut out, array)?;
    }
    out.finish()?;
    std::fs::rename(tmp, path)
}

fn write_head(out: &mut impl Write, magic: &[u8], header: &Value) -> std::io::Result<()> {
    out.write_all(magic)?;
    out.write_all(header.to_string().as_bytes())?;
    out.write_all(b"\n")
}

fn write_i32(out: &mut impl Write, values: &[i32]) -> std::io::Result<()> {
    let mut bytes = [0u8; 16 * 1024];
    for chunk in values.chunks(bytes.len() / 4) {
        for (b, v) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(chunk) {
            *b = v.to_le_bytes();
        }
        out.write_all(&bytes[..chunk.len() * 4])?;
    }
    Ok(())
}

/// Per row, its counted entity rows less the trailing all-zero ones: format 2 stores up to the last non-zero row.
fn stored_counts(labels: &Labels) -> Vec<i32> {
    let e = labels.layout.entity_ints;
    let mut at = 0;
    labels
        .entity_counts
        .iter()
        .map(|&n| {
            let rows = &labels.entities[at..at + n as usize * e];
            at += rows.len();
            rows.chunks_exact(e).rposition(|row| row.iter().any(|v| *v != 0)).map_or(0, |i| i as i32 + 1)
        })
        .collect()
}

fn write_ragged(out: &mut impl Write, labels: &Labels, stored: &[i32]) -> std::io::Result<()> {
    write_i32(out, stored)?;
    write_i32(out, &labels.headers)?;
    if stored == labels.entity_counts.as_slice() {
        return write_i32(out, &labels.entities);
    }
    let e = labels.layout.entity_ints;
    let mut at = 0;
    for (&n, &kept) in labels.entity_counts.iter().zip(stored) {
        write_i32(out, &labels.entities[at..at + kept as usize * e])?;
        at += n as usize * e;
    }
    Ok(())
}

#[cfg(test)]
#[path = "container_tests.rs"]
mod tests;
