//! Paths to the files the tests read but the repo does not ship, the skip guards for them, and
//! fixture readers. Each tree has an env override:
//! - `CRSIM_DATA`: recorded battles, corpus and fixtures (default: a `data` directory beside the
//!   repo);
//! - `CRSIM_TABLES`: the 16.635.8 game tables (default `~/.crsim/tables/16.635.8`);
//! - `CRSIM_FIXTURES`, `CRSIM_CORPUS`: those subtrees of the data root.
//!
//! A test needing one starts with `if missing(..) { return; }` (or `no_tables()`,
//! `no_fixtures()`), which prints `skipped: ...` when the files are absent.
#![allow(dead_code)]

use std::io::BufRead;
use std::panic::{UnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use serde_json::Value;

fn env_or(var: &str, default: impl FnOnce() -> PathBuf) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(default)
}

pub fn data() -> PathBuf {
    env_or("CRSIM_DATA", || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../data"))
}

pub fn tables_dir() -> PathBuf {
    env_or("CRSIM_TABLES", || {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".crsim/tables/16.635.8")
    })
}

pub fn fixtures() -> PathBuf {
    env_or("CRSIM_FIXTURES", || data().join("crsim-fixtures/16.635.8"))
}

pub fn corpus() -> PathBuf {
    env_or("CRSIM_CORPUS", || data().join("crsim-corpus/16.635.8"))
}

/// Whether `path` is absent, printing the skip line if so.
pub fn missing(path: &Path) -> bool {
    let gone = !path.exists();
    if gone {
        eprintln!("skipped: {} not found", path.display());
    }
    gone
}

pub fn no_tables() -> bool {
    missing(&tables_dir())
}

pub fn no_fixtures() -> bool {
    missing(&fixtures())
}

pub fn read_json_path(path: &std::path::Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).expect("fixture")).expect("json")
}

pub fn read_json(name: &str) -> Value {
    read_json_path(&fixtures().join(name))
}

/// JSONL lines; the fixtures escape a lone surrogate as `\uD8xx`, which serde_json refuses, so it
/// reads as U+FFFD (what the lossy token text carries).
pub fn read_lines(name: &str) -> Vec<Value> {
    let file = std::fs::File::open(fixtures().join(name)).expect("fixture");
    let reader = std::io::BufReader::new(zstd::stream::read::Decoder::new(file).expect("zstd"));
    reader
        .lines()
        .map(|l| {
            serde_json::from_str(&lone_surrogates_lossy(&l.expect("line"))).expect("json line")
        })
        .collect()
}

fn lone_surrogates_lossy(line: &str) -> String {
    let unit = |s: &str| {
        (s.len() >= 6 && s.starts_with("\\u"))
            .then(|| u16::from_str_radix(&s[2..6], 16).ok())
            .flatten()
    };
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find("\\u") {
        out.push_str(&rest[..at]);
        let here = &rest[at..];
        match unit(here) {
            Some(0xD800..=0xDBFF)
                if unit(&here[6..]).is_some_and(|lo| (0xDC00..=0xDFFF).contains(&lo)) =>
            {
                out.push_str(&here[..12]);
                rest = &here[12..];
            }
            Some(0xD800..=0xDFFF) => {
                out.push_str("\\uFFFD");
                rest = &here[6..];
            }
            _ => {
                out.push_str(&here[..2]);
                rest = &here[2..];
            }
        }
    }
    out.push_str(rest);
    out
}

thread_local! {
    static EXPECTING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The answer, or `None` for a refusal (a panic). Only these expected panics are kept off stderr.
pub fn caught<T>(f: impl FnOnce() -> T + UnwindSafe) -> Option<T> {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !EXPECTING.with(std::cell::Cell::get) {
                previous(info);
            }
        }));
    });
    EXPECTING.with(|e| e.set(true));
    let result = catch_unwind(f).ok();
    EXPECTING.with(|e| e.set(false));
    result
}

pub fn int(v: &Value) -> Option<i32> {
    v.as_i64()
        .map(|x| i32::try_from(x).expect("i32 fixture value"))
}
