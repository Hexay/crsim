//! The files outside the repo these tests read: game tables and the data dir. A test whose files are
//! missing prints `skipped: ...` and returns.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crsim_tables::battle::data::game_tables::GameTables;

/// `CRSIM_DATA`, else the `data` dir beside the workspace.
pub fn data_dir() -> PathBuf {
    std::env::var_os("CRSIM_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../data"))
}

/// Whether `path` exists; prints the skip when it does not.
pub fn present(path: &Path) -> bool {
    let ok = path.exists();
    if !ok {
        eprintln!("skipped: no {}", path.display());
    }
    ok
}

/// The tables of `version`: the dir `env_var` names if set, else ~/.crsim/tables/VERSION.
pub fn tables(env_var: Option<&str>, version: &str) -> Option<Arc<GameTables>> {
    let dir = env_var.and_then(std::env::var_os).map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".crsim/tables").join(version)
    });
    present(&dir).then(|| Arc::new(GameTables::load(&dir).expect("tables load")))
}
