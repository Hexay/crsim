//! `select_endpoint_in_bounds` against the scan it replaces (`select_endpoint` with routing's arguments), over
//! random maps, positions, ranges and flags.

use crsim_core::pathfinding::grid::reference_endpoint::{
    every_cell_in_bounds, select_endpoint, select_endpoint_in_bounds,
};
use crsim_core::pathfinding::grid::tile_map::CELL_UNITS;
use crsim_core::pathfinding::math::fixed_math;

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as i32
    }

    fn between(&mut self, low: i32, high: i32) -> i32 {
        low + self.below(high - low + 1)
    }
}

#[test]
fn same_cell_as_the_full_scan() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut found = 0;
    for case in 0..200_000 {
        let width = rng.between(1, 40);
        let height = rng.between(1, 70);
        let (map_x, map_y) = (width * CELL_UNITS, height * CELL_UNITS);
        let density = rng.below(4);
        let cells = (width * height) as usize;
        let water: Vec<bool> = (0..cells).map(|_| rng.below(4) < density).collect();
        let overlay: Vec<bool> = (0..cells).map(|_| rng.below(4) < density).collect();
        let at = |bits: &Vec<bool>, col: i32, row: i32| i32::from(bits[(row * width + col) as usize]);
        // Boundary positions (multiples of half a cell) make the equal-distance ties.
        let coordinate = |rng: &mut Rng, size: i32| {
            if rng.below(2) == 0 {
                rng.between(-1, 2 * size / CELL_UNITS + 1) * (CELL_UNITS / 2)
            } else {
                rng.between(-700, size + 700)
            }
        };
        let (unit_x, unit_y) = (coordinate(&mut rng, map_x), coordinate(&mut rng, map_y));
        let (target_x, target_y) = (coordinate(&mut rng, map_x), coordinate(&mut rng, map_y));
        let (target_col, target_row) = if rng.below(8) == 0 {
            (rng.between(-15, width + 15), rng.between(-15, height + 15))
        } else {
            (target_x / CELL_UNITS, target_y / CELL_UNITS)
        };
        let range = if rng.below(2) == 0 { rng.between(0, 9000) } else { rng.between(0, 12) * 250 };
        let (avoid, flying, ground) = (rng.below(2) == 1, rng.below(2) == 1, rng.below(2) == 1);
        let distance = |x: i32, y: i32| fixed_math::squared_distance(target_x, target_y, x, y);
        let water_bit = |col: i32, row: i32| at(&water, col, row);
        let overlay_bit = |col: i32, row: i32| at(&overlay, col, row);
        let expected = select_endpoint(
            width, height, unit_x, unit_y, target_col, target_row, range, avoid, flying, ground,
            &every_cell_in_bounds(width, height), &distance, &water_bit, &overlay_bit, None,
        );
        let actual = select_endpoint_in_bounds(
            width, height, unit_x, unit_y, target_col, target_row, target_x, range, avoid, flying, ground,
            &distance, &water_bit, &overlay_bit,
        );
        assert_eq!(actual, expected, "case {case}: {width}x{height} unit ({unit_x},{unit_y}) target ({target_x},{target_y}) cell ({target_col},{target_row}) range {range} flags {avoid} {flying} {ground}");
        found += i32::from(expected >= 0);
    }
    assert!(found > 50_000, "too few cases with an endpoint: {found}");
}
