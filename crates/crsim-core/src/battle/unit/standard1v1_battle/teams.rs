// Native-derived.
//! The 2v2 (TvT) arena: tilemap_2v2, four players' towers (x mirrored for sides 0/1, y for team 1),
//! one KingTowerMiddle per team, the king pool held by each team's primary king.

use std::sync::Arc;

use crsim_tables::battle::data::game_tables::GameTables;

use crate::battle::battle::Battle;
use crate::battle::battle_mode::BattleMode;
use crate::battle::data::failure::{Built, Failure, check_argument};
use crate::battle::entity_holder;
use crate::battle::r#match::ladder_match::TEAM_PLAYERS;
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::grid::tile_map::{CELL_UNITS, TileMap};
use crate::pathfinding::grid_entities::EntityRef;

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::tower_entity;
use crate::battle::unit::world_entity::{SIDE_TOP, team};
use super::{PlayBook, SPAWN_GROUPS, Standard1v1Battle, Towers, spawn_objects};

/// The 2v2 spawn groups of the built tower selections (`BUILT_TOWER_SELECTIONS`' SpawnGroup2v2).
pub const TEAM_TOWER_GROUPS: [&str; 4] = [
    "King_PrincessTowers2v2",
    "King_CannonTowers2v2",
    "King_KnifeTowers2v2",
    "King_ChefTowers2v2",
];
const KING_HP_PERCENT: &str = "TEAM_VS_TEAM_SUMMONER_HP_INCREASE_PERCENTAGE";
const PRINCESS_HP_PERCENT: &str = "TEAM_VS_TEAM_PRINCESS_TOWER_HP_INCREASE_PERCENTAGE";

impl Standard1v1Battle {
    // Native-derived.
    /// The 2v2 battle: `sides` holds the four players' towers in side order. Ids follow 123411
    /// tick 0: each side's spawn objects in side order (5000000..07), then team 0's and team 1's
    /// KingTowerMiddle (5000008, 5000009).
    pub fn teams(tables: &Arc<GameTables>, sides: &[Towers], towers_attack: bool) -> Built<Self> {
        check_argument(sides.len() == TEAM_PLAYERS, || {
            format!("four players' towers, got {}", sides.len())
        })?;
        check_team_towers(sides)?;
        let tile_map = TileMap::team_2v2();
        let mut world = BattleWorld::new(tile_map);
        world.load(tables)?;
        let king_percent = world.records().global_number(KING_HP_PERCENT)?;
        let princess_percent = world.records().global_number(PRINCESS_HP_PERCENT)?;
        let mut kings = [None; TEAM_PLAYERS];
        for side in 0..TEAM_PLAYERS as i32 {
            let towers = &sides[side as usize];
            let objects = spawn_objects(tables.table(SPAWN_GROUPS)?.row(&towers.spawn_group)?)?;
            for (i, object) in objects.iter().enumerate() {
                let data = world.records().unit(&object.data)?;
                let partner = BattleWorld::PARTNER_SIDES.contains(&side);
                let col = if partner { object.x } else { tile_map.width() - object.x };
                let row = if team(side) == SIDE_TOP { tile_map.height() - object.y } else { object.y };
                let level = if data.king { team_king_level(sides, side) } else { towers.level };
                let percent = if data.king { king_percent } else { princess_percent };
                let king = data.king;
                let name = format!("{}_{side}_{i}", data.name);
                let me = next_handle(&world);
                let entity =
                    tower_entity::construct(&mut world, me, data, name, side, col * CELL_UNITS, row * CELL_UNITS, level)?;
                scale_hit_points(&mut world, entity, percent)?;
                if king {
                    kings[side as usize] = Some(entity);
                    super::summoner::start_king(&mut world, tables, entity, &towers.spawn_group)?;
                }
                if !towers_attack {
                    world.tower_mut(entity).hold_fire();
                }
                entity_holder::add(&mut world, entity);
            }
        }
        for of_team in 0..2 {
            spawn_middle(&mut world, &kings, of_team, sides[of_team as usize].king_level)?;
        }
        entity_holder::cleanup(&mut world);
        Ok(Standard1v1Battle {
            world,
            battle: Battle::new(BattleMode::Endless),
            towers: sides.to_vec(),
            book: PlayBook::default(),
        })
    }
}

fn next_handle(world: &BattleWorld) -> EntityRef {
    EntityRef(u32::try_from(world.slots.len()).expect("arena below u32::MAX"))
}

fn check_team_towers(sides: &[Towers]) -> Built<()> {
    for towers in sides {
        if !TEAM_TOWER_GROUPS.contains(&towers.spawn_group.as_str()) {
            return Err(Failure::unsupported(format!(
                "the 2v2 tower selection {} is not modelled (only {})",
                towers.spawn_group,
                TEAM_TOWER_GROUPS.join(", ")
            )));
        }
    }
    Ok(())
}

// Native-derived.
/// R6: both kings of a team stand at the higher of its two king levels.
fn team_king_level(sides: &[Towers], side: i32) -> i32 {
    // R6 (crafted 20261129-074732, row 456 kt 9/11/13/15; -075610, row 23 kt 3/2/4/1): primary, partner and min each fail one.
    let of_team = team(side) as usize;
    sides[of_team].king_level.max(sides[of_team + 2].king_level)
}

// Native-derived (R6).
/// TvT scales a tower's hit points by (100 + percent)%, rounded up: every king of 123411, 194047
/// and 194856 shows 5789 = ⌈4824 × 1.2⌉.
fn scale_hit_points(world: &mut BattleWorld, entity: EntityRef, percent: i32) -> Built<()> {
    let tower = world.we_mut(entity);
    let Some(hp) = tower.hit_points.clone() else {
        return Ok(());
    };
    // R6: ceil, not round: crafted 20261129-074732's kings are 6999 = ⌈5832 × 1.2⌉ (round gives 6998 @0).
    let ceil = (i64::from(hp.maximum) * i64::from(100 + percent) + 99) / 100;
    let maximum = i32::try_from(ceil).expect("scaled hit points fit i32");
    let mut scaled_hp = HitPoints::new(maximum);
    scaled_hp.shield = hp.shield;
    scaled_hp.shield_maximum = hp.shield_maximum;
    scaled_hp.decay_step = hp.decay_step;
    tower.hit_points = Some(scaled_hp);
    tower.refresh_hit_points();
    Ok(())
}

// Native-derived.
/// The team's KingTowerMiddle (no hit points, CollisionRadius 1400) at its two kings' midpoint,
/// owned by the team's primary side (123411 tick 0: x 9000, y as the kings').
fn spawn_middle(
    world: &mut BattleWorld,
    kings: &[Option<EntityRef>; TEAM_PLAYERS],
    of_team: i32,
    level: i32,
) -> Built<()> {
    let king_of = |side: i32| {
        kings[side as usize].ok_or_else(|| Failure::unsupported(format!("side {side} spawns no king tower")))
    };
    let (primary, partner) = (king_of(of_team)?, king_of(of_team + 2)?);
    let (a, b) = (&world.we(primary).view, &world.we(partner).view);
    let (x, y) = ((a.x + b.x) / 2, a.y);
    let data = world.records().unit(BattleWorld::KING_TOWER_MIDDLE)?;
    let name = format!("{}_{of_team}_0", data.name);
    let me = next_handle(world);
    let entity = tower_entity::construct(world, me, data, name, of_team, x, y, level)?;
    entity_holder::add(world, entity);
    Ok(())
}
