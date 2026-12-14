//! GameTables loads 16.635.8 as recorded: header, table order, row order, every column as JNode
//! and every GameRow reader reads it, the action graph and the inline buffs (fixture
//! tables.jsonl.zst and the 16.635.8 tables; skipped without them).

mod common;

use common::{first_diff, outcome, probe, row_line};
use crsim_tables::Refusal;
use crsim_tables::battle::data::game_tables::GameTables;
use serde_json::{Value, json};

const CONTENT_SHA: &str = "062a11e0500c03cc041f123413b1ef1846b539a4";

fn rust_lines(tables: &GameTables) -> Vec<Value> {
    let headers: Vec<Value> = tables
        .table_names()
        .iter()
        .map(|name| {
            let t = tables.table(name).expect("table");
            json!([
                name,
                t.name(),
                t.id(),
                t.version(),
                t.content_sha(),
                t.rows().len()
            ])
        })
        .collect();
    let mut lines = vec![json!({
        "version": tables.version(),
        "contentSha": tables.content_sha(),
        "tables": headers,
        "actions": outcome(|| Ok::<_, Refusal>(tables.action_names())),
        "inline": outcome(|| Ok::<_, Refusal>(tables.inline_buff_names())),
    })];
    for name in tables.table_names() {
        for row in tables.table(&name).expect("table").rows() {
            lines.push(row_line(&name, row));
        }
    }
    for name in tables.action_names() {
        let a = tables.action(&name).expect("action");
        lines.push(json!({
            "action": a.name,
            "class": a.class_name,
            "classType": a.class_type,
            "fields": probe(a.fields()),
        }));
    }
    for name in tables.inline_buff_names() {
        lines.push(row_line(
            "inline",
            tables.inline_buff(&name).expect("inline buff"),
        ));
    }
    lines
}

#[test]
fn tables_load_as_recorded() {
    common::quiet_expected_panics();
    let Some(dir) = common::tables_dir() else { return };
    let Some(want) = common::read_lines("tables.jsonl.zst") else { return };
    let tables = GameTables::load(&dir).expect("tables load");
    assert_eq!(tables.content_sha(), CONTENT_SHA);
    assert_eq!(tables.version(), "16.635.8");
    let rust = rust_lines(&tables);
    let mut bad = Vec::new();
    for (i, (j, r)) in want.iter().zip(&rust).enumerate() {
        if let Some(d) = first_diff(j, r, &format!("line {i}")) {
            bad.push(d);
        }
    }
    let rows: usize = tables
        .table_names()
        .iter()
        .map(|n| tables.table(n).expect("t").rows().len())
        .sum();
    eprintln!(
        "compared {} lines ({} rows, {} tables)",
        want.len(),
        rows,
        tables.table_names().len()
    );
    assert_eq!(want.len(), rust.len(), "line count");
    assert!(
        bad.is_empty(),
        "{} lines differ, first: {:#?}",
        bad.len(),
        &bad[..bad.len().min(10)]
    );
}
