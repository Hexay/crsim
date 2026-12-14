//! Ring slots as BKP4 (side 0, 7 targets round (12748, 10879)) and BKP1B (one target) land them.

use super::{octagonal_length, ring_slot};

#[test]
fn octagonal_length_is_libg_0x16137c0() {
    assert_eq!(octagonal_length(500, 0), 500);
    assert_eq!(octagonal_length(-250, 750), 750 + ((250 * 53) >> 7));
    assert_eq!(octagonal_length(500, 500), 500 + ((500 * 53) >> 7));
}

#[test]
fn bkp4_ring_slots() {
    let landed = [
        (13548, 10879),
        (13251, 11500),
        (12582, 11661),
        (12030, 11229),
        (12023, 10541),
        (12569, 10100),
        (13240, 10249),
    ];
    for (k, want) in landed.iter().enumerate() {
        assert_eq!(ring_slot(12748, 10879, 800, k as i32, 7), *want, "slot {k}");
    }
}

#[test]
fn a_lone_target_takes_the_centre() {
    assert_eq!(ring_slot(8929, 16615, 800, 0, 1), (8929, 16615));
}
