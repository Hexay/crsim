use crsim_conform::diff::{Outcome, first_difference};
use crsim_conform::dump::Lines;
use std::path::PathBuf;

fn dump(name: &str, lines: &[&str]) -> PathBuf {
    let path = std::env::temp_dir().join(format!("crsim-diff-{}-{name}.jsonl", std::process::id()));
    std::fs::write(&path, lines.join("\n") + "\n").unwrap();
    path
}

fn diff(a: &[&str], b: &[&str], streams: Option<Vec<String>>) -> Outcome {
    // Tests run in parallel in one process: name the files apart.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (pa, pb) = (dump(&format!("{n}a"), a), dump(&format!("{n}b"), b));
    let out = first_difference(Lines::new(&pa, streams.clone()).unwrap(), Lines::new(&pb, streams).unwrap());
    std::fs::remove_file(pa).unwrap();
    std::fs::remove_file(pb).unwrap();
    out.unwrap()
}

const OBS0: &str = r#"{"entities":[{"hp":10,"id":5}],"tick":0}"#;
const RNG0: &str = r#"{"draws":[[4,1,"X.y:1"]],"stream":"rng","tick":0}"#;
const OBS1: &str = r#"{"entities":[{"hp":9,"id":5},{"hp":3,"id":7}],"tick":1}"#;

#[test]
fn identical_dumps() {
    assert_eq!(diff(&[OBS0, RNG0, OBS1], &[OBS0, RNG0, OBS1], None), Outcome::Identical { lines: 3 });
}

#[test]
fn reports_tick_stream_and_path() {
    let altered = r#"{"entities":[{"hp":9,"id":5},{"hp":4,"id":7}],"tick":1}"#;
    let Outcome::Differs(d) = diff(&[OBS0, RNG0, OBS1], &[OBS0, RNG0, altered], None) else { panic!() };
    assert_eq!((d.tick, d.stream.as_str(), d.path.as_str()), (1, "obs", "$.entities[1]{id=7}.hp"));
    assert_eq!((d.left.as_str(), d.right.as_str()), ("3", "4"));
}

#[test]
fn missing_line_on_either_side() {
    let Outcome::Differs(d) = diff(&[OBS0, RNG0], &[OBS0, RNG0, OBS1], None) else { panic!() };
    assert_eq!((d.tick, d.stream.as_str(), d.left.as_str(), d.right.as_str()), (1, "obs", "<end of dump>", "obs line"));
    assert_eq!((d.left_line, d.right_line), (3, 3));
}

#[test]
fn raw_difference_that_the_filter_removes_is_identical() {
    let a = r#"{"events":[{"e":"spawn"},{"e":"tick","n":1}],"stream":"events","tick":0}"#;
    let b = r#"{"events":[{"e":"spawn"},{"e":"tick","n":2}],"stream":"events","tick":0}"#;
    let open = |p: &PathBuf| {
        let filter = crsim_conform::filter::Filter { drop_events: vec!["tick".into()], ..Default::default() };
        Lines::new(p, None).unwrap().with_filter(filter)
    };
    let (pa, pb) = (dump("filter-a", &[a, OBS0]), dump("filter-b", &[b, OBS0]));
    let out = first_difference(open(&pa), open(&pb)).unwrap();
    std::fs::remove_file(pa).unwrap();
    std::fs::remove_file(pb).unwrap();
    assert_eq!(out, Outcome::Identical { lines: 2 });
}

#[test]
fn stream_is_read_from_the_top_level_key_only() {
    // A nested `stream` key, a string value that spells one, and a top-level key after both.
    let nested = r#"{"a":{"stream":"rng"},"b":"\"stream\":\"rng\"","tick":0}"#;
    let late = r#"{"a":[{"stream":"obs"}],"stream":"events" ,"tick":0}"#;
    let only_rng = Some(vec!["rng".to_string()]);
    assert_eq!(diff(&[nested, RNG0], &[nested, RNG0], only_rng), Outcome::Identical { lines: 1 });
    let only_events = Some(vec!["events".to_string()]);
    assert_eq!(diff(&[late, OBS0], &[late, OBS1], only_events), Outcome::Identical { lines: 1 });
}

#[test]
fn stream_filter_and_truncation() {
    let rng_altered = r#"{"draws":[[4,2,"X.y:1"]],"stream":"rng","tick":0}"#;
    let only_obs = Some(vec!["obs".to_string()]);
    assert_eq!(diff(&[OBS0, RNG0, OBS1], &[OBS0, rng_altered, OBS1], only_obs), Outcome::Identical { lines: 2 });
    let Outcome::Differs(d) = diff(&[OBS0, RNG0, OBS1], &[OBS0, RNG0], None) else { panic!() };
    assert_eq!((d.tick, d.right.as_str()), (1, "<end of dump>"));
}
