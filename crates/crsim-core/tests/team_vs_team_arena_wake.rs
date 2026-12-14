//! 2v2 (TvT) slice B: king activation (T4) in 20261128-123411's arena.

mod team_vs_team_arena_support;

use crsim_core::battle::unit::world_entity;
use team_vs_team_arena_support::{PARTNER_KING, PRIMARY_KING, battle, by_id, inactive, kill, no_tables, step};

#[test]
fn t4_kings_sleep_with_their_own_princess_standing() {
    if no_tables() {
        return;
    }
    let mut battle = battle();
    step(&mut battle, 120);
    for id in PRIMARY_KING.iter().chain(&PARTNER_KING) {
        assert!(inactive(&battle, *id), "king {id} woke with nothing destroyed or damaged");
    }
}

#[test]
fn t4_a_princess_death_wakes_both_kings_of_its_team() {
    if no_tables() {
        return;
    }
    let mut battle = battle();
    step(&mut battle, 10);
    kill(&mut battle.world, 5000007);
    step(&mut battle, 100);
    assert!(!inactive(&battle, PRIMARY_KING[1]) && !inactive(&battle, PARTNER_KING[1]));
    assert!(inactive(&battle, PRIMARY_KING[0]) && inactive(&battle, PARTNER_KING[0]));
}

#[test]
fn t4_a_pool_hit_wakes_the_partner_king() {
    if no_tables() {
        return;
    }
    let mut battle = battle();
    step(&mut battle, 10);
    let primary = by_id(&battle.world, PRIMARY_KING[0]);
    world_entity::take_damage(&mut battle.world, primary, 159, 0, 0, 0);
    step(&mut battle, 100);
    assert!(!inactive(&battle, PRIMARY_KING[0]) && !inactive(&battle, PARTNER_KING[0]));
    assert!(inactive(&battle, PRIMARY_KING[1]) && inactive(&battle, PARTNER_KING[1]));
}
