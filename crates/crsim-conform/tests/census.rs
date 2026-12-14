//! The build-or-refuse census equals the reference census byte for byte (fixture census.jsonl.zst in
//! `CRSIM_FIXTURES`, else DATA/crsim-fixtures/16.635.8); skipped without it or the tables.
//! `CRSIM_CENSUS_KINDS=unit,projectile` limits the check to those kinds;
//! `CRSIM_CENSUS_MATCH='"$class":"Interval"|"$class":"Group"'` to reference lines holding one of the
//! `|`-separated texts; `CRSIM_CENSUS_SHOW=n` prints the first n differing lines' first difference.

mod common;

use std::collections::BTreeMap;
use std::io::BufRead;
use std::path::{Path, PathBuf};

use crsim_conform::census;
use serde_json::Value;

fn census_path() -> PathBuf {
    std::env::var_os("CRSIM_FIXTURES")
        .map(PathBuf::from)
        .unwrap_or_else(|| common::data_dir().join("crsim-fixtures/16.635.8"))
        .join("census.jsonl.zst")
}

fn expected_lines(path: &Path) -> Vec<String> {
    let file = std::fs::File::open(path).expect("census fixture");
    let reader = std::io::BufReader::new(zstd::stream::read::Decoder::new(file).expect("zstd"));
    reader.lines().map(|l| l.expect("line")).collect()
}

fn first_diff(j: &Value, r: &Value, path: String) -> Option<String> {
    match (j, r) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, x) in a {
                match b.get(k) {
                    Some(y) => {
                        if let Some(d) = first_diff(x, y, format!("{path}.{k}")) {
                            return Some(d);
                        }
                    }
                    None => return Some(format!("{path}.{k}: missing in rust")),
                }
            }
            b.keys().find(|k| !a.contains_key(*k)).map(|k| format!("{path}.{k}: extra in rust"))
        }
        (Value::Array(a), Value::Array(b)) => {
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                if let Some(d) = first_diff(x, y, format!("{path}[{i}]")) {
                    return Some(d);
                }
            }
            (a.len() != b.len()).then(|| format!("{path}: want len {} rust len {}", a.len(), b.len()))
        }
        _ => (j != r).then(|| {
            let cut = |v: &Value| v.to_string().chars().take(300).collect::<String>();
            format!("{path}: want {} rust {}", cut(j), cut(r))
        }),
    }
}

#[test]
fn census_equals_reference() {
    let path = census_path();
    if !common::present(&path) {
        return;
    }
    let Some(tables) = common::tables(Some("CRSIM_TABLES"), "16.635.8") else { return };
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if !info.to_string().contains("not yet implemented") {
            previous(info);
        }
    }));
    let rust = census::lines(tables);
    let expected = expected_lines(&path);
    assert_eq!(expected.len(), rust.len(), "line count");
    let kinds: Option<Vec<String>> = std::env::var("CRSIM_CENSUS_KINDS")
        .ok()
        .map(|k| k.split(',').map(str::to_owned).collect());
    let matching: Option<Vec<String>> = std::env::var("CRSIM_CENSUS_MATCH")
        .ok()
        .map(|k| k.split('|').map(str::to_owned).collect());
    let show: usize = std::env::var("CRSIM_CENSUS_SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(5);
    let mut tally: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut shown = Vec::new();
    for (j, r) in expected.iter().zip(&rust) {
        let jv: Value = serde_json::from_str(j).expect("reference json");
        let kind = jv["kind"].as_str().expect("kind").to_owned();
        if kinds.as_ref().is_some_and(|k| !k.contains(&kind))
            || matching.as_ref().is_some_and(|m| !m.iter().any(|m| j.contains(m.as_str())))
        {
            continue;
        }
        let t = tally.entry(kind).or_default();
        t.1 += 1;
        if j == r {
            t.0 += 1;
        } else if shown.len() < show {
            let rv: Value = serde_json::from_str(r).expect("rust json");
            let at = format!("{}:{}", jv["kind"], jv["name"]);
            shown.push(first_diff(&jv, &rv, at.clone()).unwrap_or(format!("{at}: bytes differ")));
        }
    }
    let (equal, total) = tally.values().fold((0, 0), |a, t| (a.0 + t.0, a.1 + t.1));
    for (kind, (e, t)) in &tally {
        eprintln!("{kind}: {e}/{t}");
    }
    eprintln!("census: {equal}/{total} lines equal");
    for d in &shown {
        eprintln!("  {d}");
    }
    assert_eq!(equal, total, "census lines differ");
}
