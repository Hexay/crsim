//! crsim-corpus --tables DIR [--index OUT.jsonl] FILE.json...
//! Runs each replay document (TV fetch, recorder, server) through crsim to its end and tallies the outcome:
//! ok (the battle ended within END_SLACK ticks of the document's endTick), a refusal (reason up to its first
//! ':'), or a desync (ended early, ran long, or didn't end). --index writes one JSON line per replay: file,
//! status, mode, end ticks, winner, crowns, deck sizes.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

use crsim_bot::replay_game;
use crsim_tables::battle::data::game_tables::GameTables;
use serde_json::{Value, json};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// A replay's endTick is the client's last recorded tick; the battle's own end lands within this many.
const END_SLACK: i64 = 30;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Vec::new();
    let (mut tables_dir, mut index) = (None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--tables" => tables_dir = it.next().cloned(),
            "--index" => index = it.next().cloned(),
            f => files.push(f.to_owned()),
        }
    }
    let Some(dir) = tables_dir else {
        eprintln!("usage: crsim-corpus --tables DIR [--index OUT.jsonl] FILE.json...");
        std::process::exit(2);
    };
    let tables = Arc::new(GameTables::load(&PathBuf::from(dir)).unwrap_or_else(|e| panic!("tables: {e:?}")));
    let mut index = index.map(|p| std::fs::File::create(&p).unwrap_or_else(|e| panic!("{p}: {e}")));
    let mut tally: BTreeMap<String, usize> = BTreeMap::new();
    let start = std::time::Instant::now();
    let mut ticks = 0i64;
    for f in &files {
        let line = check(&tables, f);
        ticks += line["sim_end"].as_i64().unwrap_or(0);
        *tally.entry(line["status"].as_str().unwrap_or("?").to_owned()).or_default() += 1;
        if let Some(out) = index.as_mut() {
            let _ = writeln!(out, "{line}");
        }
    }
    let secs = start.elapsed().as_secs_f64();
    println!("{} replays in {secs:.1}s ({:.0} ticks/s)", files.len(), ticks as f64 / secs.max(1e-9));
    let mut rows: Vec<_> = tally.into_iter().collect();
    rows.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for (status, n) in rows {
        println!("{n:6}  {status}");
    }
}

fn check(tables: &Arc<GameTables>, path: &str) -> Value {
    let doc: Value = match std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string())) {
        Ok(d) => d,
        Err(e) => return json!({"file": path, "status": format!("unreadable: {e}")}),
    };
    let end = doc["endTick"].as_i64().unwrap_or(-1);
    let mode = doc["battle"]["gamemode"].clone();
    if doc["battle"].get("avatar2").is_some() {
        return json!({"file": path, "mode": mode, "status": "skipped: 2v2"});
    }
    let limit = (end + 10 * END_SLACK) as i32;
    let mut game = match std::panic::catch_unwind(|| replay_game::shadow_game(tables, &doc, limit)) {
        Ok(Ok(g)) => g,
        Ok(Err(e)) => return json!({"file": path, "mode": mode, "status": reason(&e)}),
        Err(_) => return json!({"file": path, "mode": mode, "status": "panic"}),
    };
    let sim_end = game.tick() as i64;
    let status = if !game.is_over() {
        "desync: not over".to_owned()
    } else if sim_end < end - END_SLACK {
        "desync: ended early".to_owned()
    } else if sim_end > end + END_SLACK {
        "desync: ran long".to_owned()
    } else {
        "ok".to_owned()
    };
    json!({"file": path, "mode": mode, "status": status, "doc_end": end, "sim_end": sim_end,
           "winner": game.winner(), "crowns": [game.crowns(0), game.crowns(1)],
           "decks": [deck_len(&doc, 0), deck_len(&doc, 1)], "plays": doc["cmd"].as_array().map_or(0, Vec::len)})
}

/// A refusal message up to its first ':', so the tally groups by kind rather than by value.
fn reason(e: &str) -> String {
    let short: String = e.split(':').take(2).collect::<Vec<_>>().join(":");
    short.chars().take(110).collect()
}

fn deck_len(doc: &Value, side: usize) -> usize {
    doc["battle"][format!("deck{side}")]["sp"].as_array().map_or(0, Vec::len)
}
