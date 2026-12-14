//! Test inputs outside the repo: the 16.635.8 game tables (`~/.crsim/tables/16.635.8`) and the reference
//! battles (`$CRSIM_DATA/references`); a test whose inputs are missing is skipped.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::Arc;

use crsim_tables::battle::data::game_tables::GameTables;
use serde_json::Value;

/// The data folder: `CRSIM_DATA`, else `data` beside the workspace.
pub fn data_dir() -> PathBuf {
    std::env::var_os("CRSIM_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../data"))
}

pub fn references() -> PathBuf {
    data_dir().join("references")
}

/// The 16.635.8 tables, or None after printing why the test is skipped.
pub fn tables() -> Option<Arc<GameTables>> {
    let dir = PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".crsim/tables/16.635.8");
    if !dir.is_dir() {
        eprintln!("skipped: no game tables at {}", dir.display());
        return None;
    }
    Some(Arc::new(GameTables::load(&dir).expect("tables")))
}

/// A reference's scenario under `references()`, or None after printing why the test is skipped.
pub fn reference(relative: &str) -> Option<Value> {
    let path = references().join(relative);
    if !path.is_file() {
        eprintln!("skipped: no reference at {}", path.display());
        return None;
    }
    Some(serde_json::from_slice(&std::fs::read(&path).expect("a reference")).expect("JSON"))
}
