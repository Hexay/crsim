//! 2v2 (TvT) slice B: the king pool (T3), judged against 20261128-123411.

mod team_vs_team_arena_support;

use crsim_core::battle::unit::battle_world::BattleWorld;
use crsim_core::battle::unit::standard1v1_battle::Standard1v1Battle;
use crsim_core::battle::unit::world_entity;
use crsim_core::pathfinding::combat::area_damage::{self, Area, Chain};
use crsim_core::pathfinding::combat::damage_result::DamageResult;
use crsim_core::pathfinding::grid_entities::EntityRef;
use crsim_core::pathfinding::target::validator_queries::StandardValidatorQueries;
use team_vs_team_arena_support::{PARTNER_KING, PRIMARY_KING, battle, by_id, hp, no_tables, step, tables};

#[test]
fn the_pool_king_links_partners_only_in_the_2v2_arena() {
    if no_tables() {
        return;
    }
    let mut battle = battle();
    let w = &mut battle.world;
    for team in 0..2 {
        let (primary, partner) = (by_id(w, PRIMARY_KING[team]), by_id(w, PARTNER_KING[team]));
        assert_eq!(w.pool_king(partner), Some(primary));
        assert_eq!(w.pool_king(primary), None);
        assert_eq!(w.pool_partner(primary), Some(partner));
    }
    let mut standard = Standard1v1Battle::standard(tables()).expect("1v1");
    let w = &mut standard.world;
    for side in 0..2 {
        let king = w.king_tower(side).expect("a 1v1 king");
        assert_eq!((w.pool_king(king), w.pool_partner(king)), (None, None));
    }
}

#[test]
fn t3_damage_on_a_partner_king_lands_on_its_pool() {
    if no_tables() {
        return;
    }
    let mut battle = battle();
    let w = &mut battle.world;
    let partner = by_id(w, PARTNER_KING[1]);
    let result = world_entity::take_damage(w, partner, 107, 0, 0, 0);
    assert!(result.landed && !result.died);
    assert_eq!((hp(w, PRIMARY_KING[1]), hp(w, PARTNER_KING[1])), (5789 - 107, 5789));
    assert_eq!(hp(w, PRIMARY_KING[0]), 5789);
}

#[test]
fn t3_the_pool_dies_once_and_empties_its_partner() {
    if no_tables() {
        return;
    }
    let mut battle = battle();
    let w = &mut battle.world;
    let partner = by_id(w, PARTNER_KING[1]);
    let result = world_entity::take_damage(w, partner, 1_000_000, 0, 0, 0);
    assert!(result.died);
    world_entity::die(w, partner, None);
    assert_eq!((hp(w, PRIMARY_KING[1]), hp(w, PARTNER_KING[1])), (0, 0));
    assert!(!world_entity::take_damage(w, partner, 10, 0, 0, 0).died);
    let listed: Vec<i32> = w.holder.entities().iter().map(|&e| w.base_id(e)).collect();
    assert!(listed.contains(&PRIMARY_KING[1]) && listed.contains(&PARTNER_KING[1]));
}

struct Hits;

impl area_damage::Queries<BattleWorld> for Hits {
    fn damage(&mut self, w: &mut BattleWorld, victim: EntityRef, damage: i32, hit_id: i32) -> DamageResult {
        world_entity::take_damage(w, victim, damage, hit_id, 0, 0)
    }
}

/// An area of side 2's: `tower_damage` 25, Arrows' on crown towers at 123411's level.
fn side2_area(w: &mut BattleWorld, x: i32, y: i32, radius: i32, chain: Option<&mut Chain>) -> usize {
    let owner = w.we(by_id(w, 5000005)).targeting.clone();
    let entities = w.present();
    let area = Area::new(x, y, radius, 100, 25, 0, 0, false, true, true, false);
    let outcome =
        area_damage::damage_chained(w, &owner, &entities, &area, chain, &StandardValidatorQueries, &mut Hits);
    outcome.victims.len()
}

/// 123411 after its first tick: the present list an area reads is filled by the tick's passes.
fn stepped_battle() -> Standard1v1Battle {
    let mut battle = battle();
    step(&mut battle, 1);
    battle
}

#[test]
fn t3_an_area_over_both_kings_hits_the_pool_once() {
    if no_tables() {
        return;
    }
    let mut battle = stepped_battle();
    let w = &mut battle.world;
    // 123411 ticks 2262/2266/2270: side 2's Arrows at (8500, 28500), -25 a wave.
    for wave in 1..=3 {
        assert_eq!(side2_area(w, 8500, 28500, 3000, None), 1);
        assert_eq!((hp(w, PRIMARY_KING[1]), hp(w, PARTNER_KING[1])), (5789 - 25 * wave, 5789));
    }
}

#[test]
fn t3_a_chain_takes_the_pair_once() {
    if no_tables() {
        return;
    }
    let mut battle = stepped_battle();
    let w = &mut battle.world;
    let mut chain = Chain::default();
    assert_eq!(side2_area(w, 7000, 29000, 500, Some(&mut chain)), 1);
    assert_eq!(side2_area(w, 11000, 29000, 500, Some(&mut chain)), 0);
    assert_eq!(hp(w, PRIMARY_KING[1]), 5789 - 25);
}
