//! Pathfinding conformance: every targeting.jsonl.zst probe replayed as it was recorded.
//! Each probe's runSelection and defaultTarget run on a fresh SelectionChain over a fresh
//! SpatialIndex (rebuilt in indexOrder), a copy of the recorded TargetingState and a host answering
//! the battle's questions from that run's recorded calls; outputs and the call sequence must match.

mod pathfinding_fixture_replay;
mod pathfinding_target_fixture;
mod pathfinding_targeting_replay;

// The fixture already loads common/mod.rs; a second `mod common` trips clippy::duplicate_mod.
use pathfinding_target_fixture::common;

use std::panic::AssertUnwindSafe;
use std::time::Instant;

use crsim_core::pathfinding::index::spatial_index::SpatialIndex;
use crsim_core::pathfinding::target::selection_chain::SelectionChain;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use pathfinding_fixture_replay::{Tally, for_each_line, int, manifest_count, text};
use pathfinding_targeting_replay::host::Host;
use pathfinding_targeting_replay::{Sample, diff, state};
use serde_json::{Value, json};

struct Run {
    out: Value,
    calls: Value,
    unrecorded: Vec<String>,
}

fn replay(
    sample: &Sample,
    chain: &SelectionChain,
    t: &TargetingState,
    rec: &Value,
    selection: bool,
) -> Run {
    let mut host = Host::new(sample, &rec["calls"]);
    let mut index = SpatialIndex::new(sample.cells_wide, sample.cells_high);
    index.rebuild(&host, &sample.order);
    let mut chain = chain.clone();
    let mut t = t.clone();
    let ids = &sample.ids;
    let out = common::caught(AssertUnwindSafe(|| {
        if selection {
            let result = chain.run_selection(&mut t, &index, &mut host);
            let o = &chain.outcome;
            json!({
                "result": ids.json(result),
                "reference": ids.json(t.reference),
                "stateAfter": state::after(&t, ids),
                "outcome": {
                    "resumeRequested": o.resume_requested,
                    "routePreparationRequested": o.route_preparation_requested,
                    "hasRoutePreparer": o.route_preparer,
                },
                "onStartingAttackCalls": host.starting_attacks,
            })
        } else {
            json!({"result": ids.json(chain.default_target(&t, &index, &mut host))})
        }
    }));
    let errored = out.is_none();
    let mut out = out.unwrap_or_else(|| json!({}));
    out["error"] = json!(errored);
    Run {
        out,
        calls: Value::Array(host.rec.log.take()),
        unrecorded: host.rec.unrecorded.take(),
    }
}

/// The recorded run outputs in `replay`'s shape (`error` as thrown-or-not; the text is in the detail).
fn expected(rec: &Value, selection: bool) -> Value {
    let errored = !rec["error"].is_null();
    let mut want = json!({"error": errored});
    if !errored {
        let keys: &[&str] = if selection {
            &["result", "reference", "stateAfter", "outcome", "onStartingAttackCalls"]
        } else {
            &["result"]
        };
        for &k in keys {
            want[k] = rec[k].clone();
        }
    }
    want
}

#[test]
fn targeting_probes_match_the_fixture() {
    if common::no_fixtures() || pathfinding_target_fixture::no_tables() {
        return;
    }
    let started = Instant::now();
    let flag_bits = pathfinding_target_fixture::bits();
    let mut tally = Tally::default();
    for_each_line("targeting.jsonl.zst", |line| {
        let mut sample = Sample::new(&line, flag_bits);
        let at = format!("case {} tick {}", text(&line, "case"), int(&line, "tick"));
        for p in line["probes"].as_array().expect("probes") {
            let (chain, t) = sample.chain(p);
            let owner = int(p, "ownerId");
            for (kind, selection) in [("runSelection", true), ("defaultTarget", false)] {
                let rec = if selection { &p["selection"] } else { &p["defaultTarget"] };
                let run = replay(&sample, &chain, &t, rec, selection);
                let want = expected(rec, selection);
                tally.record(kind, run.out == want, || {
                    format!("{kind} {at} owner {owner} (recorded error {}): {}", rec["error"], diff(&want, &run.out))
                });
                let calls_equal = run.calls == rec["calls"] && run.unrecorded.is_empty();
                tally.record(&format!("{kind} calls"), calls_equal, || {
                    format!(
                        "{kind} calls {at} owner {owner}: unrecorded {:?}\n    want {}\n    got {}",
                        run.unrecorded, rec["calls"], run.calls
                    )
                });
            }
        }
    });
    println!("targeting: replayed in {:.1}s", started.elapsed().as_secs_f64());
    let probes = manifest_count("targeting");
    let replayed = tally.total_of("runSelection");
    tally.finish("targeting");
    assert_eq!(replayed, probes, "probes replayed vs manifest");
}
