//! JNode against recorded answers over the edge set, GameRow readers over an edge row, and
//! `double_to_string` over sampled doubles (recorded fixture jnode_edges.json; skipped without it).

mod common;

use common::{extra, first_diff, probe, readers, row_line};
use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::num_parse::double_to_string;
use serde_json::{Map, Value, json};

fn edges() -> Map<String, Value> {
    let text = include_str!("data/jnode_edges.json");
    serde_json::from_str(text).expect("edge json")
}

#[test]
fn edge_values_answer_leniently() {
    common::quiet_expected_panics();
    let Some(want) = common::read_json("jnode_edges.json") else { return };
    let edges = edges();
    let mut rust: Vec<Value> = edges
        .iter()
        .map(|(k, v)| json!([k, probe(JNode::new(v)), extra(JNode::new(v))]))
        .collect();
    rust.push(json!(["<missing>", probe(JNode(None)), extra(JNode(None))]));
    let want_values = want["values"].as_array().expect("values");
    let mut bad = Vec::new();
    for (j, r) in want_values.iter().zip(&rust) {
        if let Some(d) = first_diff(j, r, &j[0].to_string()) {
            bad.push(d);
        }
    }
    assert_eq!(want_values.len(), rust.len(), "edge count");
    assert!(
        bad.is_empty(),
        "{} edge mismatches:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn edge_row_reads_as_recorded() {
    common::quiet_expected_panics();
    let Some(want) = common::read_json("jnode_edges.json") else { return };
    let row = GameRow::new("edges", "EdgeRow", 0, None, edges(), None);
    let line = row_line("edges", &row);
    assert_eq!(first_diff(&want["row"], &line, "row"), None);
    let absent = readers(&row, "__absent__");
    assert_eq!(first_diff(&want["absent"], &absent, "absent"), None);
}

#[test]
fn double_to_string_matches_recorded() {
    let Some(want) = common::read_json("jnode_edges.json") else { return };
    let mut bad = Vec::new();
    let doubles = want["doubles"].as_array().expect("doubles");
    for case in doubles {
        let bits = case[0].as_i64().expect("bits");
        let d = f64::from_bits(bits as u64);
        let expected = case[1].as_str().expect("text");
        let got = double_to_string(d);
        if got != expected {
            bad.push(format!("{bits:#x}: want {expected} rust {got}"));
        }
    }
    assert!(doubles.len() > 50_000);
    assert!(
        bad.is_empty(),
        "{} mismatches, first: {:?}",
        bad.len(),
        &bad[..bad.len().min(10)]
    );
}
