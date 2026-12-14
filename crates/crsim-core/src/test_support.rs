//! Game tables for the in-crate tests. The repo ships none: each version's tables come from an env
//! override (`CRSIM_TABLES`, `CRSIM_TABLES_17456`), else `~/.crsim/tables/<version>`. A test whose
//! tables are absent starts with `let Some(..) = tables() else { return };` and so skips, printing
//! `skipped: ...`.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use crsim_tables::battle::data::game_tables::GameTables;

use crate::battle::data::battle_records::BattleRecords;

type Loaded = OnceLock<Option<(Arc<GameTables>, Arc<BattleRecords>)>>;

fn load(cell: &'static Loaded, var: &str, version: &str) -> Option<&'static (Arc<GameTables>, Arc<BattleRecords>)> {
    let dir = std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".crsim/tables").join(version)
    });
    let loaded = cell.get_or_init(|| {
        dir.exists().then(|| {
            let tables = Arc::new(GameTables::load(&dir).expect("tables load"));
            let records = Arc::new(BattleRecords::new(tables.clone()));
            (tables, records)
        })
    });
    if loaded.is_none() {
        eprintln!("skipped: no {version} game tables at {} (set {var})", dir.display());
    }
    loaded.as_ref()
}

/// The 16.635.8 tables and their records, or `None` (skip line printed) without them.
pub fn tables() -> Option<&'static (Arc<GameTables>, Arc<BattleRecords>)> {
    static LOADED: Loaded = OnceLock::new();
    load(&LOADED, "CRSIM_TABLES", "16.635.8")
}

/// The 17.456 tables and their records, or `None` (skip line printed) without them.
pub fn tables_17456() -> Option<&'static (Arc<GameTables>, Arc<BattleRecords>)> {
    static LOADED: Loaded = OnceLock::new();
    load(&LOADED, "CRSIM_TABLES_17456", "17.456.261206")
}

/// The 16.635.8 records alone.
pub fn records() -> Option<&'static Arc<BattleRecords>> {
    tables().map(|(_, records)| records)
}
