//! Every column a 17.456.261206 table sets is read by crsim, guarded by its loader, refused, or
//! ignored here with a reason (lists.rs). A column in none fails: data the simulator would silently
//! skip, as it skipped support_cards.SummonerAction (the Chef's cooking) until batch t.
//! Reads are the census's records plus every 17.456 native and sweep battle, played strictly.

use std::collections::BTreeSet;

use crsim_core::battle::data::game_versions;
use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_tables::GameTables;
use crsim_tables::battle::data::read_audit;

use super::lists::{IGNORED, INDEXED, INHERITED, INHERITED_NEW, LOADER_GUARDED, REFUSED};
use super::play;

/// Every set column is read, refused or ignored; `read` is the audit after the census and the pass.
pub fn check(tables: &GameTables, read: &BTreeSet<(String, String)>) {
    let is_read = |t: &str, c: &str| read.contains(&(t.to_owned(), c.to_owned()));
    let ignored: BTreeSet<(&str, &str)> = IGNORED
        .iter()
        .flat_map(|(_, tables)| tables.iter().flat_map(|(t, cols)| cols.iter().map(move |c| (*t, *c))))
        .collect();
    let refused: BTreeSet<(&str, &str)> = REFUSED.iter().map(|(t, c, _)| (*t, *c)).collect();
    let inherited: BTreeSet<(&str, &str)> = INHERITED
        .iter()
        .flat_map(|(t, cols)| cols.iter().map(move |c| (*t, *c)))
        .chain(INHERITED_NEW.iter().flat_map(|(t, _, cols)| cols.iter().map(move |c| (*t, *c))))
        .collect();
    let mut unread = Vec::new();
    let mut counts = (0, 0, 0, 0);
    for table in tables.table_names() {
        if LOADER_GUARDED.iter().any(|(t, _)| *t == table) {
            continue;
        }
        let set: BTreeSet<String> = tables.table(&table).expect("table").rows().flat_map(|r| r.set_columns()).collect();
        for column in set {
            let key = (table.as_str(), column.as_str());
            if refused.contains(&key) {
                counts.2 += 1;
            } else if is_read(&table, &column) {
                counts.0 += 1;
            } else if ignored.contains(&key) {
                counts.1 += 1;
            } else if inherited.contains(&key) {
                counts.3 += 1;
            } else {
                unread.push(format!("(\"{table}\", \"{column}\")"));
            }
        }
    }
    let by_index: Vec<_> = read
        .iter()
        .filter(|(t, c)| c == read_audit::INDEX && !INDEXED.iter().any(|(i, _)| i == t))
        .map(|(t, _)| t)
        .collect();
    let stale: Vec<_> = ignored.union(&inherited).filter(|(t, c)| is_read(t, c)).collect();
    let unchecked: Vec<_> = refused.iter().filter(|(t, c)| !is_read(t, c)).collect();
    println!(
        "column coverage: {} read, {} ignored, {} inherited, {} refused, {} unread",
        counts.0, counts.1, counts.3, counts.2, unread.len()
    );
    assert!(unread.is_empty(), "set columns crsim neither reads nor ignores: {}", unread.join(", "));
    assert!(stale.is_empty(), "ignored columns crsim now reads: {stale:?}");
    assert!(unchecked.is_empty(), "refused columns no battle checks: {unchecked:?}");
    assert!(by_index.is_empty(), "tables crsim reads by row index without a reason: {by_index:?}");
}

#[test]
fn inherited_columns_take_only_16_635_8_values_in_17_456() {
    let (Some(old), Some(new)) = (play::tables(game_versions::DATA_16_635_8), play::tables_17()) else { return };
    let mut drift = Vec::new();
    for (table, columns) in INHERITED {
        let (old, new) = (old.table(table).expect("table"), new.table(table).expect("table"));
        for column in *columns {
            let value = |row: &GameRow| row.columns().get(*column).filter(|v| !v.is_null()).cloned();
            let seen: Vec<_> = old.rows().filter_map(value).collect();
            for row in new.rows() {
                let now = value(row);
                let ok = if old.has(row.name()) {
                    now == value(old.row(row.name()).expect("row"))
                } else {
                    now.as_ref().is_none_or(|v| seen.contains(v))
                };
                if !ok {
                    drift.push(format!("{table}.{column} of {}", row.name()));
                }
            }
        }
    }
    assert!(drift.is_empty(), "inherited columns with values 16.635.8 never conformed on: {drift:?}");
}

#[test]
fn new_tables_inherited_columns_take_only_16_635_8_values() {
    let (Some(old), Some(new)) = (play::tables(game_versions::DATA_16_635_8), play::tables_17()) else { return };
    let mut drift = Vec::new();
    for (table, sources, columns) in INHERITED_NEW {
        let new = new.table(table).expect("table");
        for column in *columns {
            let value = |row: &GameRow| row.columns().get(*column).filter(|v| !v.is_null()).cloned();
            let seen: Vec<_> =
                sources.iter().flat_map(|s| old.table(s).expect("table").rows().filter_map(value)).collect();
            drift.extend(new.rows().filter(|r| value(r).is_some_and(|v| !seen.contains(&v))).map(|r| {
                format!("{table}.{column} of {}", r.name())
            }));
        }
    }
    assert!(drift.is_empty(), "new-table inherited columns with values 16.635.8 never conformed on: {drift:?}");
}
