//! crsim-netvocab --tables DIR[,DIR..] [--extend FILE] --out FILE
//!   writes a net vocabulary (crsim_env::net_vocab): version 1, the sorted union of the tables' names; with
//!   --extend, FILE's names at their ids and the tables' new names appended. Check the result into
//!   crates/crsim-env/data/net_vocab.json.
//! crsim-netvocab --tables DIR[,DIR..] --check
//!   whether the pinned net vocabulary maps every name of each tables folder.
//! crsim-netvocab --tables DIR[,DIR..] --missing
//!   lists each tables folder's row and buff names the pinned net vocabulary lacks.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use crsim_env::net_vocab::NetVocab;
use crsim_env::vocab::Vocabulary;
use crsim_tables::battle::data::game_tables::GameTables;
use serde_json::Value;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("crsim-netvocab: {e}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let vocabs: Vec<Vocabulary> = get("--tables")
        .ok_or("--tables DIR[,DIR..]")?
        .split(',')
        .map(|dir| {
            let tables = Arc::new(GameTables::load(&PathBuf::from(dir)).map_err(|e| format!("{dir}: {e:?}"))?);
            Vocabulary::new(&tables)
        })
        .collect::<Result<_, _>>()?;
    if args.iter().any(|a| a == "--missing") {
        for v in &vocabs {
            let absent = NetVocab::pinned().map_lenient(v).absent_messages();
            println!("{}: {} names the pinned net vocabulary lacks", v.data_version(), absent.len());
            absent.iter().for_each(|m| println!("  {m}"));
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--check") {
        let net = NetVocab::pinned();
        for v in &vocabs {
            net.map(v)?;
            println!("{}: mapped by net vocabulary v{} ({} names, {})", v.data_version(), net.version(),
                     net.names().len(), net.hash());
        }
        return Ok(());
    }
    let previous = match get("--extend") {
        Some(file) => {
            let doc: Value = serde_json::from_slice(&std::fs::read(&file).map_err(|e| format!("{file}: {e}"))?)
                .map_err(|e| format!("{file}: {e}"))?;
            Some(NetVocab::from_json(&doc)?)
        }
        None => None,
    };
    let net = NetVocab::build(previous.as_ref(), &vocabs.iter().collect::<Vec<_>>())?;
    let out = get("--out").ok_or("--out FILE")?;
    let text = serde_json::to_string_pretty(&net.to_json()).map_err(|e| e.to_string())? + "\n";
    std::fs::write(&out, text).map_err(|e| format!("{out}: {e}"))?;
    println!("net vocabulary v{}: {} names, {} buffs, hash {}", net.version(), net.names().len(),
             net.buff_names().len(), net.hash());
    Ok(())
}
