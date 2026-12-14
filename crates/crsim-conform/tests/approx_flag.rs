//! The approximate 17.456 mode (--approx-17456) lives outside crsim: these bins refuse it, and no crsim crate
//! names it, so label, env and suite results stay strict.

use std::path::{Path, PathBuf};
use std::process::Command;

const FLAG: &str = "--approx-17456";

fn crates_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("dir").map(|e| e.expect("entry").path()) {
        if entry.is_dir() {
            sources(&entry, out);
        } else if entry.extension().is_some_and(|x| x == "rs" || x == "toml" || x == "py") {
            out.push(entry);
        }
    }
}

#[test]
fn conformance_bins_refuse_the_flag() {
    let bins = [
        env!("CARGO_BIN_EXE_crsim-suite"),
        env!("CARGO_BIN_EXE_crsim-smoke"),
        env!("CARGO_BIN_EXE_crsim-census"),
        env!("CARGO_BIN_EXE_crsim-route"),
        env!("CARGO_BIN_EXE_crsim-diff"),
    ];
    for bin in bins {
        let run = Command::new(bin).args([FLAG, "/nonexistent"]).output().expect("runs");
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(!run.status.success(), "{bin} accepted {FLAG}");
        assert!(!stderr.contains("approx:"), "{bin}: {stderr}");
    }
}

#[test]
fn no_crate_names_the_approximate_mode() {
    let mut files = Vec::new();
    sources(&crates_dir(), &mut files);
    let this = Path::new(file!()).file_name().expect("name");
    let named: Vec<_> = files
        .iter()
        .filter(|f| f.file_name() != Some(this))
        .filter(|f| std::fs::read_to_string(f).is_ok_and(|s| s.contains("approx_17456") || s.contains(FLAG)))
        .collect();
    assert!(named.is_empty(), "names the approximate mode: {named:?}");
}
