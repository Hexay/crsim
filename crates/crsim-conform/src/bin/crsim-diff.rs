//! crsim-diff LEFT RIGHT [--streams obs,rng,events,state] [--drop-events a,b] [--keep-events a,b]
//! [--entity-ids LO-HI|none]
//! Exit 0 identical, 1 differs, 2 error.

use crsim_conform::diff::{Outcome, first_difference};
use crsim_conform::dump::Lines;
use crsim_conform::filter::Filter;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: crsim-diff LEFT RIGHT [--streams obs,rng,events,state] \
                     [--drop-events a,b] [--keep-events a,b] [--entity-ids LO-HI|none]";

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("crsim-diff: {e}");
            ExitCode::from(2)
        }
    }
}

fn list(value: Option<String>, flag: &str) -> Result<Vec<String>, String> {
    let value = value.ok_or_else(|| format!("{flag} needs a list"))?;
    Ok(value.split(',').map(str::to_string).collect())
}

fn run() -> Result<bool, String> {
    let mut paths = Vec::new();
    let mut streams = None;
    let mut filter = Filter::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--streams" => streams = Some(list(args.next(), "--streams")?),
            "--drop-events" => filter.drop_events = list(args.next(), "--drop-events")?,
            "--keep-events" => filter.keep_events = Some(list(args.next(), "--keep-events")?),
            "--entity-ids" => {
                let ids = args.next().ok_or("--entity-ids needs LO-HI or none")?;
                filter.entity_ids = Some(Filter::parse_ids(&ids)?);
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(true);
            }
            _ => paths.push(PathBuf::from(arg)),
        }
    }
    let [left, right] = paths.as_slice() else {
        return Err("expected two dump files".into());
    };
    let open = |p: &PathBuf| {
        Lines::new(p, streams.clone())
            .map(|l| l.with_filter(filter.clone()))
            .map_err(|e| format!("{}: {e}", p.display()))
    };
    match first_difference(open(left)?, open(right)?)? {
        Outcome::Identical { lines } => {
            println!("identical: {lines} lines");
            Ok(true)
        }
        Outcome::Differs(d) => {
            println!("first difference: tick {} stream {} path {}", d.tick, d.stream, d.path);
            println!("  left  (line {}): {}", d.left_line, d.left);
            println!("  right (line {}): {}", d.right_line, d.right);
            Ok(false)
        }
    }
}
