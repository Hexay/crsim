//! FixedMath and TrigTables equal the recorded results over exhaustive ranges (FNV-1a 64
//! digests) and sampled sets (fixture fixed_math.json).

mod common;

use common::{caught, int};
use crsim_core::pathfinding::math::fixed_math as fm;
use crsim_core::pathfinding::math::trig_tables;
use serde_json::Value;

type F1 = fn(i32) -> i32;
type F2 = fn(i32, i32) -> i32;

fn mix(mut h: u64, value: i32) -> u64 {
    for byte in value.to_le_bytes() {
        h ^= u64::from(byte);
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

fn one(name: &str) -> F1 {
    match name {
        "isqrt" => fm::isqrt,
        "sine1024" => fm::sine1024,
        _ => panic!("no unary case {name}"),
    }
}

fn two(name: &str) -> F2 {
    match name {
        "angleOfVector" | "angleOfVectorNear" => fm::angle_of_vector,
        "approxDistance" => fm::approx_distance,
        "guardedSumOfSquares" | "guardedSumOfSquaresNeg" | "guardedSumOfSquaresNear" => {
            fm::guarded_sum_of_squares
        }
        "guardedDistance" | "guardedDistanceNear" => fm::guarded_distance,
        "div" | "divSmall" => fm::div,
        "divOrZero" | "divOrZeroSmall" => fm::div_or_zero,
        "mod" | "modSmall" => fm::modulo,
        _ => panic!("no binary case {name}"),
    }
}

fn rows<'a>(doc: &'a Value, name: &str) -> &'a [Value] {
    doc["sampled"][name]
        .as_array()
        .unwrap_or_else(|| panic!("no sampled set {name}"))
}

fn ints(row: &Value) -> Vec<Option<i32>> {
    row.as_array().expect("row").iter().map(int).collect()
}

#[test]
fn trig_tables_equal_the_fixture() {
    if common::no_fixtures() {
        return;
    }
    let doc = common::read_json("fixed_math.json");
    let sine: Vec<i32> = doc["sine"]
        .as_array()
        .expect("sine")
        .iter()
        .filter_map(int)
        .collect();
    let atan: Vec<i32> = doc["atan"]
        .as_array()
        .expect("atan")
        .iter()
        .filter_map(int)
        .collect();
    assert_eq!(trig_tables::sine_table(), sine);
    assert_eq!(trig_tables::atan_table(), atan);
}

#[test]
fn exhaustive_ranges_equal_the_fixture() {
    if common::no_fixtures() {
        return;
    }
    let doc = common::read_json("fixed_math.json");
    let cases = doc["exhaustive"].as_array().expect("exhaustive");
    assert_eq!(cases.len(), 7);
    for case in cases {
        let name = case["name"].as_str().expect("name");
        let (lo, hi) = (int(&case["lo"]).expect("lo"), int(&case["hi"]).expect("hi"));
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        if matches!(name, "isqrt" | "sine1024") {
            let f = one(name);
            for n in lo..=hi {
                h = mix(h, f(n));
            }
        } else {
            let f = two(name);
            for x in lo..=hi {
                for y in lo..=hi {
                    h = mix(h, f(x, y));
                }
            }
        }
        assert_eq!(
            format!("{h:x}"),
            case["digest"].as_str().expect("digest"),
            "{name} {lo}..={hi}"
        );
    }
}

#[test]
fn sampled_binary_sets_equal_the_fixture() {
    if common::no_fixtures() {
        return;
    }
    let doc = common::read_json("fixed_math.json");
    let names = [
        "guardedSumOfSquares",
        "guardedSumOfSquaresNear",
        "guardedDistance",
        "guardedDistanceNear",
        "approxDistance",
        "angleOfVector",
        "angleOfVectorNear",
        "div",
        "divOrZero",
        "mod",
        "divSmall",
        "divOrZeroSmall",
        "modSmall",
    ];
    for name in names {
        let f = two(name);
        for row in rows(&doc, name) {
            let r = ints(row);
            let (a, b) = (r[0].expect("a"), r[1].expect("b"));
            assert_eq!(caught(|| f(a, b)), r[2], "{name}({a}, {b})");
        }
    }
    for row in rows(&doc, "divEdge") {
        let r = ints(row);
        let (a, b) = (r[0].expect("a"), r[1].expect("b"));
        let got = [
            caught(|| fm::div(a, b)),
            caught(|| fm::div_or_zero(a, b)),
            caught(|| fm::modulo(a, b)),
        ];
        assert_eq!(got.to_vec(), r[2..].to_vec(), "divEdge({a}, {b})");
    }
}

#[test]
fn sampled_sets_equal_the_fixture() {
    if common::no_fixtures() {
        return;
    }
    let doc = common::read_json("fixed_math.json");
    for row in rows(&doc, "isqrtInt") {
        let r = ints(row);
        let n = r[0].expect("n");
        assert_eq!(caught(|| fm::isqrt(n)), r[1], "isqrt({n})");
    }
    for row in rows(&doc, "isqrtLong") {
        let n = row[0].as_i64().expect("n");
        assert_eq!(
            fm::isqrt_long(n),
            row[1].as_i64().expect("root"),
            "isqrt({n})"
        );
    }
    for row in rows(&doc, "s32") {
        let v = row[0].as_i64().expect("v");
        assert_eq!(Some(fm::s32(v)), int(&row[1]), "s32({v})");
    }
    for row in rows(&doc, "sine1024Edge") {
        let r = ints(row);
        assert_eq!(Some(fm::sine1024(r[0].expect("d"))), r[1]);
    }
    for row in rows(&doc, "guardedSumOfSquares3") {
        let r: Vec<i32> = ints(row).into_iter().map(|v| v.expect("int")).collect();
        assert_eq!(fm::guarded_sum_of_squares3(r[0], r[1], r[2]), r[3], "{r:?}");
    }
    for row in rows(&doc, "squaredDistance") {
        let r: Vec<i32> = ints(row).into_iter().map(|v| v.expect("int")).collect();
        assert_eq!(fm::squared_distance(r[0], r[1], r[2], r[3]), r[4], "{r:?}");
    }
    for row in rows(&doc, "rotate1024") {
        let r: Vec<i32> = ints(row).into_iter().map(|v| v.expect("int")).collect();
        let mut v = [r[0], r[1]];
        fm::rotate1024(&mut v, r[2]);
        assert_eq!(v, [r[3], r[4]], "{r:?}");
    }
    for row in rows(&doc, "normalize") {
        let r: Vec<i32> = ints(row).into_iter().map(|v| v.expect("int")).collect();
        let mut v = [r[0], r[1]];
        let length = fm::normalize(&mut v, r[2]);
        assert_eq!((length, v), (r[3], [r[4], r[5]]), "{r:?}");
    }
}
