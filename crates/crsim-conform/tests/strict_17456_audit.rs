//! The audits of what a strict 17.456 battle reaches, over one pass of every native and sweep
//! scenario (play.rs): column coverage, the late drain's reach and the spawn-tick skip's reach.
//! Skipped without the 16.635.8 and 17.456 tables or the scenarios (see common).

mod common;
#[path = "strict_17456_audit/column_coverage.rs"]
mod column_coverage;
#[path = "strict_17456_audit/late_drain_reach.rs"]
mod late_drain_reach;
#[path = "strict_17456_audit/lists.rs"]
mod lists;
#[path = "strict_17456_audit/play.rs"]
mod play;
#[path = "strict_17456_audit/spawn_tick_skips.rs"]
mod spawn_tick_skips;

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use crsim_conform::census;
use crsim_core::battle::data::game_versions;
use crsim_tables::battle::data::read_audit;

#[test]
fn one_strict_pass_reads_every_set_column_and_reaches_only_pinned_rows() {
    let cases = play::scenarios();
    if cases.is_empty() {
        eprintln!("skipped: no 17.456 scenarios under {}", common::data_dir().display());
        return;
    }
    // Loaded before the audit starts: 16.635.8's reads must not count.
    let Some(old) = play::tables(game_versions::DATA_16_635_8) else { return };
    read_audit::start();
    let Some(tables) = play::tables_17() else { return };
    census::lines(Arc::clone(&tables));
    let (late, skips) = (Mutex::new(BTreeSet::new()), Mutex::new(BTreeSet::new()));
    play::play_all(&cases, &tables, |battle| {
        let seen = battle.world.hits.late_reach.get_or_insert_with(BTreeSet::new);
        late.lock().expect("late").extend(std::mem::take(seen));
        let seen = battle.world.spawn_tick_skips.get_or_insert_with(BTreeSet::new);
        skips.lock().expect("skips").extend(std::mem::take(seen));
    });
    // Snapshot before the checks: reading action delays would count as reads.
    let read = read_audit::reads();
    column_coverage::check(&tables, &read);
    late_drain_reach::check(&late.into_inner().expect("late"));
    spawn_tick_skips::check(&old, &tables, &skips.into_inner().expect("skips"));
}
