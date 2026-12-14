use super::map_refusal;

#[test]
fn a_standard_arena_only_card_refuses_off_the_1v1_and_2v2_arenas() {
    assert_eq!(map_refusal("BarbarianKing", true, false), None);
    assert_eq!(map_refusal("BarbarianKing", false, true), None);
    assert_eq!(map_refusal("ArcherQueen_EV1", false, true), None);
    assert_eq!(
        map_refusal("ArcherQueen_EV1", false, false).as_deref(),
        Some("ArcherQueen_EV1 on a map other than the 1v1 and 2v2 arenas: no native")
    );
    assert_eq!(
        map_refusal("BarbarianKing", false, false).as_deref(),
        Some("BarbarianKing on a map other than the 1v1 and 2v2 arenas: no native")
    );
    assert_eq!(map_refusal("ArcherQueen", false, false), None);
    assert_eq!(map_refusal("Knight", false, false), None);
}
