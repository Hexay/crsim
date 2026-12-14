//! crsim-plays --tables DIR --out OUT.jsonl [--threads N] [--wide OUT.csv] [--list PATHS.txt] FILE.json...
//! Steps each 1v1 replay through crsim and writes its opponent-model record (oppmodel::record) as one JSON line;
//! --wide also writes a CSV of per-candidate features (oppmodel::features) with the eval split's test flag.
//! Refused, desynced and 2v2 replays are skipped and tallied.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use std::panic::AssertUnwindSafe;

use crsim_bot::deckinfo;
use crsim_bot::oppmodel::features::{self, History};
use crsim_bot::oppmodel::{held_out, record};
use crsim_tables::battle::data::game_tables::GameTables;
use serde_json::Value;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mut tables_dir, mut out, mut threads, mut wide) = (None, None, 4usize, None::<String>);
    let mut files = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--tables" => tables_dir = it.next().cloned(),
            "--out" => out = it.next().cloned(),
            "--threads" => threads = it.next().and_then(|s| s.parse().ok()).unwrap_or(threads),
            "--wide" => wide = it.next().cloned(),
            "--list" => {
                let list = it.next().cloned().unwrap_or_default();
                let text = std::fs::read_to_string(&list).unwrap_or_else(|e| panic!("{list}: {e}"));
                files.extend(text.lines().filter(|l| !l.is_empty()).map(str::to_owned));
            }
            f => files.push(f.to_owned()),
        }
    }
    let (Some(dir), Some(out)) = (tables_dir, out) else {
        eprintln!("usage: crsim-plays --tables DIR --out OUT.jsonl [--threads N] FILE.json...");
        std::process::exit(2);
    };
    let tables = Arc::new(GameTables::load(&PathBuf::from(dir)).unwrap_or_else(|e| panic!("tables: {e:?}")));
    let sink = Mutex::new(std::io::BufWriter::new(std::fs::File::create(&out).unwrap_or_else(|e| panic!("{out}: {e}"))));
    let tally: Mutex<BTreeMap<String, usize>> = Mutex::default();
    let plays = Mutex::new(0usize);
    let start = std::time::Instant::now();
    let wide_sink = wide.as_ref().map(|p| {
        Mutex::new((std::io::BufWriter::new(std::fs::File::create(p).unwrap_or_else(|e| panic!("{p}: {e}"))), false))
    });
    let chunk = files.len().div_ceil(threads.max(1)).max(1);
    let (tables, sink_ref, tally_ref, plays_ref, wide_ref) = (&tables, &sink, &tally, &plays, &wide_sink);
    std::thread::scope(|s| {
        for (part_no, part) in files.chunks(chunk).enumerate() {
            s.spawn(move || {
                let (sink, tally, plays) = (sink_ref, tally_ref, plays_ref);
                for (i, f) in part.iter().enumerate() {
                    let status = match one(tables, f, part_no * chunk + i, wide_ref.is_some()) {
                        Ok((line, csv, header)) => {
                            *plays.lock().unwrap() += line["plays"].as_array().map_or(0, Vec::len);
                            let _ = writeln!(sink.lock().unwrap(), "{line}");
                            if let (Some(w), Some(h)) = (wide_ref, header) {
                                let mut w = w.lock().unwrap();
                                if !w.1 {
                                    let _ = writeln!(w.0, "play,test,trophies,label,{h}");
                                    w.1 = true;
                                }
                                let _ = w.0.write_all(csv.as_bytes());
                            }
                            "ok".to_owned()
                        }
                        Err(e) => e.split(':').next().unwrap_or("?").to_owned(),
                    };
                    *tally.lock().unwrap().entry(status).or_default() += 1;
                }
            });
        }
    });
    sink.into_inner().unwrap().flush().unwrap();
    if let Some(w) = wide_sink {
        w.into_inner().unwrap().0.flush().unwrap();
    }
    println!("{} replays, {} plays in {:.1}s -> {out}", files.len(), plays.into_inner().unwrap(), start.elapsed().as_secs_f64());
    for (status, n) in tally.into_inner().unwrap() {
        println!("{n:6}  {status}");
    }
}

/// The replay's record, and with `wide` its feature rows (features::rows, prefixed `play,test,trophies`) and header.
fn one(tables: &Arc<GameTables>, path: &str, id: usize, wide: bool) -> Result<(Value, String, Option<String>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("unreadable: {e}"))?;
    let doc: Value = serde_json::from_slice(&bytes).map_err(|e| format!("unreadable: {e}"))?;
    if doc["battle"].get("avatar2").is_some() {
        return Err("skipped 2v2".to_owned());
    }
    let test = u8::from(held_out(path));
    let (mut csv, mut header) = (String::new(), None);
    let mut deck = None;
    let mut hist = History::default();
    let mut n = 0;
    let rec = std::panic::catch_unwind(AssertUnwindSafe(|| {
        record::extract_with(tables, &doc, |game, p| {
            if wide {
                let trophies = doc["battle"][format!("avatar{}", p.side)]["scr"].as_i64().unwrap_or(-1);
                let d = deckinfo::current(&mut deck, game);
                let h = features::rows(game, p, &d, &hist, &format!("{id}_{n},{test},{trophies}"), &mut csv);
                header = header.take().or(h);
            }
            hist.push(p.side, &p.card, p.tick);
            n += 1;
        })
    }))
    .map_err(|_| "panic".to_owned())??;
    Ok((rec.to_json(path), csv, header))
}
