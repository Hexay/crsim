//! The deploy tests that need no battle: the formations, the map check's bounds and the
//! card placement's offsets. Left out: the card placement's altered-table case and the placement
//! search (both build a Standard1v1Battle).

use std::sync::Arc;

use super::card_placement::{self, CardPlacementResult};
use super::deploy_card::{DeployCard, DeployCardListed};
use super::{formation, map_check};
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::unit::unit_data::UnitData;
use crate::pathfinding::grid::tile_map::TileMap;
use crate::test_support::records;

fn card(records: &BattleRecords, name: &str) -> DeployCard {
    (*records.card(name).expect("card")).clone()
}

#[test]
fn map_check_the_bounds_and_the_cell() {
    let Some(records) = records() else { return };
    let knight = card(records, "Knight");
    let map = TileMap::standard_1v1();
    for (x, y, code) in [
        (3500, 10000, 0),
        (-499, 10000, 0),
        (-500, 10000, 15),
        (3500, -500, 16),
        (3500, -499, 19),
        (18000, 10000, 17),
        (17999, 10000, 0),
        (3500, 32000, 18),
        (4500, 16250, 19),
    ] {
        assert_eq!(map_check::check(map, &knight, x, y), code, "({x}, {y})");
    }
}

#[test]
fn a_listed_offset_turns_by_side_and_half() {
    let Some(records) = records() else { return };
    let unit = card(records, "Knight").unit.expect("unit");
    let second = DeployCardListed::without_delay(unit, -1000, 1000);
    assert_eq!(card_placement::list_offset(&second, true, false, 0, 3500, 36), vec![1000, -1000]);
    assert_eq!(card_placement::list_offset(&second, true, false, 0, 14500, 36), vec![1000, -1000]);
    assert_eq!(card_placement::list_offset(&second, true, false, 1, 8999, 36), vec![-1000, 1000]);
    assert_eq!(card_placement::list_offset(&second, true, false, 1, 9000, 36), vec![1000, 1000]);
    assert_eq!(card_placement::list_offset(&second, false, false, 1, 14500, 36), vec![-1000, 1000]);
}

#[test]
fn a_17_456_mirrored_list_turns_by_half_alone() {
    let Some(records) = records() else { return };
    let unit = card(records, "Knight").unit.expect("unit");
    let second = DeployCardListed::without_delay(unit, -1000, 1000);
    assert_eq!(card_placement::list_offset(&second, true, true, 0, 8499, 36), vec![-1000, -1000]);
    assert_eq!(card_placement::list_offset(&second, true, true, 0, 9000, 36), vec![1000, -1000]);
    assert_eq!(card_placement::list_offset(&second, true, true, 1, 8999, 36), vec![-1000, 1000]);
    assert_eq!(card_placement::list_offset(&second, false, true, 0, 3500, 36), vec![1000, -1000]);
}

/// The card with no radius of its own, the given groups and staggers (no execute action, the
/// character named when nothing is listed).
fn with_groups(
    c: &DeployCard,
    unit: UnitData,
    count: i32,
    secondary: Option<UnitData>,
    secondary_count: i32,
    delay_ms: i32,
    delay_second_ms: i32,
) -> DeployCard {
    DeployCard {
        unit: Some(Arc::new(unit)),
        count,
        secondary: secondary.map(Arc::new),
        secondary_count,
        summon_radius: 0,
        summon_deploy_delay_ms: delay_ms,
        summon_deploy_delay_second_ms: delay_second_ms,
        on_execute_action: None,
        names_character: c.listed.is_empty(),
        ..c.clone()
    }
}

fn place_bottom(card: &DeployCard) -> CardPlacementResult {
    card_placement::place(TileMap::standard_1v1(), card, 3500, 10000, 0, &[], true, true)
}

fn starts(result: &CardPlacementResult) -> Vec<String> {
    result
        .units
        .iter()
        .map(|u| {
            let s = u.start.as_ref().expect("a start");
            format!("{} {}", s.state, s.wait_ms)
        })
        .collect()
}

#[test]
fn the_first_units_columns_serve_every_index() {
    let Some(records) = records() else { return };
    let rascals = card(records, "Rascals");
    let mut boy = (**rascals.unit.as_ref().expect("boy")).clone();
    boy.collision_radius = 750;
    boy.spawn_angle_shift = 0;
    boy.deploy_time_ms = 1000;
    let mut girl = (**rascals.secondary.as_ref().expect("girl")).clone();
    girl.collision_radius = 400;
    girl.spawn_angle_shift = 40;
    girl.deploy_time_ms = 0;
    let result = place_bottom(&with_groups(&rascals, boy, 1, Some(girl), 2, 0, 100));
    assert_eq!(result.units.len(), 3);
    for unit in &result.units {
        let expected =
            formation::offset(unit.index, 1, 750, 0, 1, result.origin_lane, 0, 2, true, true);
        assert_eq!(vec![unit.dx, unit.dy], expected, "unit {}", unit.index);
    }
    assert_eq!(starts(&result), ["4 -1", "11 100", "11 200"]);

    let gang = card(records, "GoblinGang");
    let mut goblin = (**gang.unit.as_ref().expect("goblin")).clone();
    goblin.collision_radius = 500;
    goblin.spawn_angle_shift = 0;
    let mut spear = (**gang.secondary.as_ref().expect("spear")).clone();
    spear.spawn_angle_shift = 40;
    let ring = place_bottom(&with_groups(&gang, goblin, 3, Some(spear), 3, 100, 100));
    for unit in &ring.units {
        let expected =
            formation::offset(unit.index, 3, 500, 0, 1, ring.origin_lane, 0, 3, true, true);
        assert_eq!(vec![unit.dx, unit.dy], expected, "goblin {}", unit.index);
    }
}

#[test]
fn the_raw_second_count() {
    let Some(records) = records() else { return };
    let knight = card(records, "Knight");
    let unit = (**knight.unit.as_ref().expect("unit")).clone();
    let radius = unit.collision_radius;
    let c = with_groups(
        &knight,
        unit,
        knight.count,
        None,
        2,
        knight.summon_deploy_delay_ms,
        knight.summon_deploy_delay_second_ms,
    );
    let result = place_bottom(&c);
    assert_eq!(result.units.len(), 1, "the second group places none");
    let unit = &result.units[0];
    let got = vec![unit.dx, unit.dy];
    assert_eq!(got, formation::offset(0, 1, radius, 0, 1, result.origin_lane, 0, 2, true, true));
    assert_ne!(got, vec![0, 0], "a ring place, not the point");
}
