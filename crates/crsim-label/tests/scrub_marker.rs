//! A replay carrying the scrub marker (src/scrub.rs) is refused by the labeller and the outcome; the same replay
//! unmarked labels and runs as before. Inputs: see tests/common; skipped without them.

mod common;

use crsim_env::config::EnvConfig;
use crsim_env::ladder::Shared;
use crsim_label::labeller::label;
use crsim_label::outcome::outcome;
use crsim_label::scrub::MARKER;
use serde_json::json;

const CASE: &str = "16.635.8/battles/20261128-041545/scenario.json";

#[test]
fn a_marked_replay_is_refused_and_an_unmarked_one_labels() {
    let Some(tables) = common::tables() else { return };
    let Some(plain) = common::reference(CASE) else { return };
    let shared = Shared::new(tables.clone(), EnvConfig::default()).expect("config");
    let mut marked = plain.clone();
    marked[MARKER] = json!({"ids": "salted"});

    let labels = label(&shared, &plain);
    assert_eq!(labels.refusal, None);
    assert!(labels.rows() > 0);
    let run = outcome("plain", &plain, &tables);
    assert!(run["status"] != "refused" && run["status"] != "error", "{run}");

    let refused = label(&shared, &marked);
    let reason = refused.refusal.as_deref().expect("a marked replay is refused");
    assert!(reason.starts_with("unsupported: a scrubbed replay copy") && reason.ends_with("(scrubbed.ids=salted)"),
            "{reason}");
    assert_eq!(refused.rows(), 0);
    let stopped = outcome("marked", &marked, &tables);
    assert_eq!(stopped["status"], "refused", "{stopped}");
    assert_eq!(stopped["input"], "scrubbed.ids");
    assert!(stopped["feature"].as_str().is_some_and(|f| f.starts_with("a scrubbed replay copy")), "{stopped}");
}
