//! A process-wide record of the (table, column) pairs any `GameRow` reads, off unless a
//! test turns it on. The column-coverage test (crsim-conform tests/column_coverage.rs) proves every
//! set column of a data version is read or deliberately ignored.

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// The column name a read of the row's index (`GameRow::index`) is recorded under.
pub const INDEX: &str = "#index";

static ON: AtomicBool = AtomicBool::new(false);
static READS: Mutex<BTreeSet<(String, String)>> = Mutex::new(BTreeSet::new());

/// Starts recording reads (in this process, for every thread).
pub fn start() {
    ON.store(true, Ordering::Relaxed);
}

/// The reads recorded so far.
pub fn reads() -> BTreeSet<(String, String)> {
    READS.lock().expect("read audit poisoned").clone()
}

pub(crate) fn record(table: &str, column: &str) {
    if ON.load(Ordering::Relaxed) {
        READS.lock().expect("read audit poisoned").insert((table.to_owned(), column.to_owned()));
    }
}
