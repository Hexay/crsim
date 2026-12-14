//! crsim-census --tables DIR: prints the build-or-refuse census (`census::lines`) of a tables folder,
//! one JSON line per record call, so two data versions' censuses can be diffed by row name.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use crsim_conform::census;
use crsim_tables::battle::data::game_tables::GameTables;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [flag, dir] = args.as_slice() else {
        eprintln!("usage: crsim-census --tables DIR");
        return ExitCode::from(2);
    };
    if flag != "--tables" {
        eprintln!("usage: crsim-census --tables DIR");
        return ExitCode::from(2);
    }
    let tables = match GameTables::load(&PathBuf::from(dir)) {
        Ok(t) => Arc::new(t),
        Err(e) => {
            eprintln!("crsim-census: {e}");
            return ExitCode::from(2);
        }
    };
    // census::lines reports each panic as an outcome; the default hook would print every one.
    std::panic::set_hook(Box::new(|_| {}));
    let mut out = std::io::stdout().lock();
    for line in census::lines(tables) {
        if writeln!(out, "{line}").is_err() {
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
