//! 2v2 (TvT) slice B: the arena and towers (T1, T5, R6), judged against the native 4-side
//! observations of 20261128-123411. The pool (T3) is in team_vs_team_arena_pool.rs, king
//! activation (T4) in team_vs_team_arena_wake.rs.

mod team_vs_team_arena_support;

use std::io::BufRead;

use serde_json::Value;

use crsim_core::battle::deploy::placement_search;
use crsim_core::battle::r#match::ladder_match::{ClearedKind, LadderWorld};
use crsim_core::battle::unit::battle_world::BattleWorld;
use crsim_core::battle::unit::standard1v1_battle::Standard1v1Battle;
use crsim_core::pathfinding::grid::tile_map::{BLOCKED_BIT, TileMap};
use crsim_core::pathfinding::grid_entities::EntityRef;
use team_vs_team_arena_support::{STEM, arena, battle, by_id, data, missing, no_tables, refusal, tables, towers};

/// The native observation at tick 0, or `None` (after the skip line) when it is absent.
fn native_tick0() -> Option<Value> {
    let path = data()
        .join("references/16.635.8-2v2/battles")
        .join(STEM)
        .join("observations.jsonl.zst");
    if missing(&path) {
        return None;
    }
    let file = std::fs::File::open(&path).expect("the native observations");
    let mut reader = std::io::BufReader::new(zstd::stream::read::Decoder::new(file).expect("zstd"));
    let mut line = String::new();
    reader.read_line(&mut line).expect("tick 0");
    Some(serde_json::from_str(&line).expect("json"))
}

fn tower_row(world: &BattleWorld, entity: EntityRef) -> Value {
    let e = world.we(entity);
    let (hp, max_hp) = match &e.hit_points {
        Some(hp) => (Value::from(hp.hit_points), Value::from(hp.maximum)),
        None => (Value::Null, Value::Null),
    };
    serde_json::json!({
        "id": world.base_id(entity), "row": e.data.name, "side": e.view.side,
        "x": e.view.x, "y": e.view.y, "hp": hp, "max_hp": max_hp,
    })
}

#[test]
fn t1_tick0_towers_match_the_native_observation() {
    if no_tables() {
        return;
    }
    let Some(tick0) = native_tick0() else { return };
    let battle = battle();
    let world = &battle.world;
    let ours: Vec<Value> = world.holder.entities().iter().map(|&e| tower_row(world, e)).collect();
    let native: Vec<Value> = tick0["entities"]
        .as_array()
        .expect("entities")
        .iter()
        .map(|e| {
            serde_json::json!({
                "id": e["id"], "row": e["row"], "side": e["side"], "x": e["x"], "y": e["y"],
                "hp": e["hp"], "max_hp": e["max_hp"],
            })
        })
        .collect();
    assert_eq!(ours, native);
}

#[test]
fn t5_the_2v2_map_blocks_the_king_area() {
    let map = TileMap::team_2v2();
    assert_eq!((map.width(), map.height()), (36, 64));
    for row in [2, 8, 55, 61] {
        assert!(map.is_blocked(18, row) && !map.is_not_placeable(18, row));
        assert!((map.bits(18, row) & 0x50) != 0, "MapCheck's not-placeable bits");
    }
    assert_eq!(map.bits(12, 2), BLOCKED_BIT);
    assert!(!map.is_blocked(18, 20));
}

#[test]
fn t5_the_middle_is_a_building_with_no_hit_points() {
    if no_tables() {
        return;
    }
    let battle = battle();
    let w = &battle.world;
    for (id, side) in [(5000008, 0), (5000009, 1)] {
        let middle = w.we(by_id(w, id));
        assert_eq!(middle.data.name, "KingTowerMiddle");
        assert!(middle.hit_points.is_none() && middle.view.building && middle.view.occludes);
        assert_eq!((middle.view.side, middle.view.collision_radius, middle.view.crown_tower), (side, 1400, false));
    }
}

#[test]
fn r3_the_tiebreaker_clears_the_middles_and_keeps_the_crown_towers() {
    if no_tables() {
        return;
    }
    let battle = battle();
    let w = &battle.world;
    for id in 5000000..=5000009 {
        let expected = if id >= 5000008 { ClearedKind::Character } else { ClearedKind::Tower };
        assert_eq!(LadderWorld::cleared_kind(w, by_id(w, id)), expected, "{id}");
    }
}

#[test]
fn t5_partners_share_their_teams_deploy_mask() {
    if no_tables() {
        return;
    }
    let battle = battle();
    let card = battle.world.records().card("Knight").expect("Knight");
    let entities = battle.placement_entities(|_, _| true);
    let mask = |side| placement_search::mask(battle.world.tile_map, &card, side, &entities);
    assert_eq!(mask(0), mask(2));
    assert_eq!(mask(1), mask(3));
    let stride = battle.world.tile_map.width() >> 1;
    let cell = |side, col: i32, row: i32| mask(side)[(row * stride + col) as usize];
    // Own half mid-lane: open for the team, closed for the enemy.
    assert!(cell(0, 4, 10) && !cell(1, 4, 10));
    // The king pair and the middle at (9000, 3000): no deploy.
    assert!(!cell(0, 9, 3) && !cell(0, 7, 3) && !cell(0, 11, 3));
}

fn king_maxima(levels: [i32; 4]) -> Vec<i32> {
    let battle = arena(levels).expect("2v2 arena");
    let w = &battle.world;
    [5000000, 5000002, 5000004, 5000006]
        .map(|id| w.we(by_id(w, id)).hit_points.as_ref().expect("hp").maximum)
        .to_vec()
}

#[test]
fn r6_both_kings_of_a_team_take_its_higher_level() {
    // Crafted 20261129-074732 (row 456, kt 9/11/13/15): team 0's kings both 6999, team 1's both 8439.
    if no_tables() {
        return;
    }
    assert_eq!(king_maxima([9, 11, 13, 15]), king_maxima([13, 15, 13, 15]));
    assert_eq!(king_maxima([4, 2, 3, 1]), king_maxima([4, 2, 4, 2]));
}

#[test]
fn r6_scaled_king_hit_points_round_up() {
    if no_tables() {
        return;
    }
    let (level, base) = (1..=15)
        .map(|level| {
            let mut standard = Standard1v1Battle::at_level(tables(), level).expect("1v1");
            let king = standard.world.king_tower(0).expect("king");
            (level, standard.world.we(king).hit_points.as_ref().expect("hp").maximum)
        })
        .find(|(_, maximum)| (1..50).contains(&(maximum * 120 % 100)))
        .expect("a king level where ceil and round differ");
    assert_eq!(king_maxima([level; 4]), vec![(base * 120 + 99) / 100; 4]);
}

#[test]
fn refuses_a_2v2_tower_selection_that_is_not_built() {
    if no_tables() {
        return;
    }
    let mut sides = towers([11; 4]);
    sides[3].spawn_group = "GoblinQueen_SpawnAbility2v2".to_owned();
    let text = refusal(Standard1v1Battle::new(tables(), &sides, true));
    assert!(text.contains("the 2v2 tower selection GoblinQueen_SpawnAbility2v2 is not modelled"), "{text}");
}
