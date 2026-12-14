//! LaneAssignmentTest and the tile map's kept road cells.

use crsim_core::pathfinding::grid::lane_assignment::{
    lane, lane_with_tiles, nearest_road, road_cells,
};
use crsim_core::pathfinding::grid::tile_map::{CELL_UNITS, ROAD_ID_MASK, TileMap};

fn map() -> &'static TileMap {
    TileMap::standard_1v1()
}

fn bits(col: i32, row: i32) -> i32 {
    map().bits(col, row)
}

fn standard_lane(x: i32, y: i32) -> i32 {
    lane_with_tiles(
        map().width(),
        map().height(),
        map().width(),
        x,
        y,
        -1,
        0,
        bits,
    )
}

#[test]
fn assigns_the_left_lane_on_the_left_half_and_the_right_lane_on_the_right_half() {
    assert_eq!(standard_lane(3500, 10000), 1);
    assert_eq!(standard_lane(14500, 10000), 2);
    assert_eq!(standard_lane(3500, 25500), 1);
    assert_eq!(standard_lane(14500, 25500), 2);
}

#[test]
fn assigns_the_right_lane_on_the_centre_line() {
    assert_eq!(standard_lane(9000, 12000), 2);
    assert_eq!(standard_lane(9000, 3000), 2);
}

#[test]
fn finds_the_nearest_road_of_a_cell() {
    let (w, h) = (map().width(), map().height());
    assert_eq!(nearest_road(w, h, 7, 20, bits), 1);
    assert_eq!(nearest_road(w, h, 0, 0, bits), 1);
    assert_eq!(nearest_road(w, h, 35, 63, bits), 2);
}

/// Columns 1 and 2 carry road 1, columns 5 and 6 road 2; the map is 8 by 4 cells.
fn two_roads(col: i32, _row: i32) -> i32 {
    if col == 1 || col == 2 {
        return 1;
    }
    if col == 5 || col == 6 { 2 } else { 0 }
}

fn one_road(col: i32, _row: i32) -> i32 {
    if col == 3 { 1 } else { 0 }
}

fn one_road_two(col: i32, _row: i32) -> i32 {
    if col == 3 { 2 } else { 0 }
}

fn synthetic_lane(tiles: fn(i32, i32) -> i32, x: i32, ref_x: i32, flag: i32) -> i32 {
    lane_with_tiles(8, 4, 8, x, 750, ref_x, flag, tiles)
}

#[test]
fn a_reference_on_the_other_half_does_not_swap_when_the_two_searches_disagree() {
    assert_eq!(synthetic_lane(two_roads, 750, 2750, 0), 1);
    assert_eq!(synthetic_lane(two_roads, 2750, 750, 0), 2);
}

#[test]
fn a_set_flag_skips_the_reference_search_entirely() {
    assert_eq!(synthetic_lane(two_roads, 750, 2750, 1), 1);
}

#[test]
fn swaps_the_two_lanes_when_both_searches_agree_and_the_halves_differ() {
    assert_eq!(synthetic_lane(one_road, 750, 2750, 0), 2);
    assert_eq!(synthetic_lane(one_road, 2750, 750, 0), 2);
    assert_eq!(synthetic_lane(one_road_two, 750, 2750, 0), 1);
    assert_eq!(synthetic_lane(one_road_two, 2750, 750, 0), 1);
}

#[test]
fn does_not_swap_while_position_and_reference_share_a_half() {
    assert_eq!(synthetic_lane(one_road, 1750, 2250, 0), 1);
    assert_eq!(synthetic_lane(one_road_two, 1750, 2250, 0), 2);
}

#[test]
fn leaves_a_road_id_outside_one_and_two_alone() {
    let road_three = |col: i32, _: i32| if col == 3 { 3 } else { 0 };
    assert_eq!(lane_with_tiles(8, 4, 8, 750, 750, -1, 0, road_three), 3);
    assert_eq!(lane_with_tiles(8, 4, 8, 750, 750, 2750, 0, road_three), 3);
}

#[test]
fn answers_no_lane_without_roads_or_without_columns() {
    assert_eq!(
        lane_with_tiles(8, 4, 8, 750, 750, -1, 0, |_: i32, _: i32| 0),
        0
    );
    assert_eq!(lane_with_tiles(0, 4, 8, 750, 750, -1, 0, two_roads), 0);
}

/// The search over every cell of the map, as it ran before the map kept its road cells.
fn whole_map_lane(map: &TileMap, x: i32, y: i32, reference_x: i32, flag: i32) -> i32 {
    let col = x / CELL_UNITS;
    let row = y / CELL_UNITS;
    let mut nearest_to_position = 0;
    let mut distance_to_position = i32::MAX;
    let mut nearest_to_reference = -1;
    let mut distance_to_reference = i32::MAX;
    let mut opposite_halves = false;
    let plain = reference_x == -1 || (flag & 1) != 0;
    let shifted_col = (x + 5) / CELL_UNITS;
    let reference_col = reference_x / CELL_UNITS;
    let half = map.width() / 2;
    for scan_col in 0..map.width() {
        for scan_row in 0..map.height() {
            let road_id = map.bits(scan_col, scan_row) & ROAD_ID_MASK;
            if road_id < 1 {
                continue;
            }
            let dy2 = (scan_row - row) * (scan_row - row);
            let from_position = dy2 + (scan_col - col) * (scan_col - col);
            let from_reference = dy2 + (scan_col - reference_col) * (scan_col - reference_col);
            if !plain && from_reference < distance_to_reference {
                nearest_to_reference = road_id;
                distance_to_reference = from_reference;
            }
            let closer = from_position <= distance_to_position;
            if from_position < distance_to_position {
                nearest_to_position = road_id;
                distance_to_position = from_position;
            }
            if !plain && closer && !opposite_halves {
                if reference_x > x {
                    opposite_halves = reference_col > half && shifted_col <= half;
                } else if reference_x < x {
                    opposite_halves = reference_col < half && shifted_col >= half;
                }
            }
        }
    }
    if !plain && opposite_halves && nearest_to_position == nearest_to_reference {
        return match nearest_to_reference {
            1 => 2,
            2 => 1,
            other => other,
        };
    }
    nearest_to_position
}

#[test]
fn the_tile_maps_road_cells_answer_as_a_scan_of_the_whole_map() {
    let map = map();
    let mut checked = 0;
    for x in (0..map.width_units()).step_by(350) {
        for y in (0..map.height_units()).step_by(700) {
            for reference_x in [-1, 0, 4000, 8995, 9000, 9005, 14000, 17999] {
                for flag in 0..=1 {
                    let kept = lane(map, x, y, reference_x, flag);
                    let context = format!("x {x} y {y} reference {reference_x} flag {flag}");
                    assert_eq!(
                        kept,
                        whole_map_lane(map, x, y, reference_x, flag),
                        "{context}"
                    );
                    let w = map.width();
                    let scanned =
                        lane_with_tiles(w, map.height(), w, x, y, reference_x, flag, bits);
                    assert_eq!(kept, scanned, "{context}");
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 10_000);
}

#[test]
fn the_tile_map_keeps_its_road_cells_in_scan_order() {
    let map = map();
    let cells = map.road_cells();
    assert_eq!(
        cells,
        road_cells(map.width(), map.height(), bits).as_slice()
    );
    // TileMapTest.countsRoadCellsPerLane: 346 cells each of roads 1 and 2.
    assert_eq!(cells.len(), 3 * (346 + 346));
    let mut previous = (-1, -1);
    for cell in cells.as_chunks::<3>().0 {
        assert_eq!(map.road_id(cell[0], cell[1]), cell[2]);
        assert!((cell[0], cell[1]) > previous, "columns outer, rows inner");
        previous = (cell[0], cell[1]);
    }
    let synthetic = TileMap::new(3, 2, &[0, 1, 0, 2, 0, 131]);
    assert_eq!(synthetic.road_cells(), [0, 1, 2, 1, 0, 1, 2, 1, 3]);
}
