//! The bundled standard 1v1 map loads to the recorded TileMap (fixture tilemap.json),
//! and the loader refuses malformed text.

mod common;

use common::{caught, int};
use crsim_core::pathfinding::grid::tile_map::TileMap;
use crsim_core::pathfinding::grid::tile_map_loader::parse;

#[test]
fn standard_map_equals_the_fixture() {
    if common::no_fixtures() {
        return;
    }
    let want = common::read_json("tilemap.json");
    let map = TileMap::standard_1v1();
    assert_eq!(Some(map.width()), int(&want["width"]));
    assert_eq!(Some(map.height()), int(&want["height"]));
    assert_eq!(Some(map.width_units()), int(&want["widthUnits"]));
    assert_eq!(Some(map.height_units()), int(&want["heightUnits"]));
    let bits: Vec<i32> = want["bits"]
        .as_array()
        .expect("bits")
        .iter()
        .filter_map(int)
        .collect();
    let mut got = Vec::new();
    for row in 0..map.height() {
        for col in 0..map.width() {
            got.push(map.bits(col, row));
        }
    }
    assert_eq!(got.len(), 36 * 64);
    assert_eq!(got, bits);
}

#[test]
fn loader_reads_and_refuses_malformed_text() {
    let map = parse("# c\n\n 1 2 130\r\n4\t5 6\r7 8 9\n", "t");
    assert_eq!((map.width(), map.height()), (3, 3));
    assert_eq!(map.bits(2, 0), 130 & 0x7f);
    assert_eq!(map.bits(0, 2), 7);
    assert!(caught(|| parse("1 2\n3\n", "t")).is_none());
    assert!(caught(|| parse("1 x\n", "t")).is_none());
    assert!(caught(|| parse("# only\n", "t")).is_none());
    assert!(caught(|| map.bits(3, 0)).is_none());
}
