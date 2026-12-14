//! Building placement, ghost summons, the
//! creation inset and the refusals of unestablished spawns.

use std::sync::Arc;

use super::{PLACEMENT_ROWS, standing};
use crate::battle::deploy::card_placement::CREATION_INSET;
use crate::battle::deploy::placement_search;
use crate::battle::entity_holder;
use crate::battle::spawn::spawn_arguments::SpawnArguments;
use crate::battle::spawn::spawn_perform::PlacementSearch;
use crate::battle::spawn::spawn_placement;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity;
use crate::battle::unit::unit_data::UnitData;
use crate::battle::unit::world_entity::thrown;
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::grid::cell_tests;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::EntityRef;

pub fn building_placement<'a>(
    w: &'a BattleWorld,
    owner: EntityRef,
    child: &Arc<UnitData>,
) -> BuildingPlacement<'a> {
    building_placement_on_side(w, owner, w.we(owner).side(), child)
}

/// The search for an owner that is no world entity (a projectile's ActionSpawn), on its side.
pub fn building_placement_on_side<'a>(
    w: &'a BattleWorld,
    owner: EntityRef,
    side: i32,
    child: &Arc<UnitData>,
) -> BuildingPlacement<'a> {
    BuildingPlacement { w, owner, side, child: child.clone() }
}

/// The PlacementSearch a building placement uses, over the owner and the child's data.
pub struct BuildingPlacement<'a> {
    pub w: &'a BattleWorld,
    pub owner: EntityRef,
    pub side: i32,
    pub child: Arc<UnitData>,
}

impl PlacementSearch for BuildingPlacement<'_> {
    fn place(&mut self, x: i32, y: i32) -> Vec<i32> {
        let w = self.w;
        let clamped_x = 0.max(x.min(w.tile_map.width() * CELL_UNITS - 1));
        let clamped_y = 0.max(y.min(w.tile_map.height() * CELL_UNITS - 1));
        let radius = self.child.collision_radius;
        let column = clamped_x / CELL_UNITS;
        let start = clamped_y / CELL_UNITS;
        if !building_over_excluding(w, clamped_x, clamped_y, radius, self.owner)
            && cell_standable(w, column, start)
        {
            return vec![clamped_x, clamped_y];
        }
        let down = (self.side & 1) == 0;
        let footprint = placement_search::footprint(&self.child);
        for k in 1..=PLACEMENT_ROWS {
            let row = if down { start - k } else { start + k };
            let low = row - footprint / 2;
            let high = row + footprint / 2;
            if !cell_standable(w, column, low) || !cell_standable(w, column, high) {
                continue;
            }
            let middle = (low + high) / 2 * CELL_UNITS;
            if building_over(w, clamped_x, middle, radius) {
                continue;
            }
            return vec![clamped_x, (low + if down { -footprint } else { footprint }) * CELL_UNITS];
        }
        vec![x, y]
    }
}

pub fn cell_standable(w: &BattleWorld, column: i32, row: i32) -> bool {
    if column < 0 || row < 0 || column >= w.grid.width || row >= w.grid.height {
        return false;
    }
    cell_tests::cell_blocked(&w.grid, column * CELL_UNITS, row * CELL_UNITS) == 0
}

pub fn building_over(w: &BattleWorld, x: i32, y: i32, radius: i32) -> bool {
    building_over_leaving(w, x, y, radius, None)
}

pub fn building_over_excluding(
    w: &BattleWorld,
    x: i32,
    y: i32,
    radius: i32,
    excluded: EntityRef,
) -> bool {
    building_over_leaving(w, x, y, radius, Some(excluded))
}

/// `buildingOver(x, y, radius, excluded)` with a nullable `excluded`.
fn building_over_leaving(
    w: &BattleWorld,
    x: i32,
    y: i32,
    radius: i32,
    excluded: Option<EntityRef>,
) -> bool {
    for &entity in w.holder.entities() {
        if Some(entity) == excluded {
            continue;
        }
        let Some(building) = w.as_we(entity) else {
            continue;
        };
        if !building.view.building {
            continue;
        }
        let dx = x.wrapping_sub(building.view.x);
        let dy = y.wrapping_sub(building.view.y);
        let squared = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
        let reach = building.view.collision_radius + radius;
        if squared != i32::MAX && (squared as u32) < (reach.wrapping_mul(reach) as u32) {
            return true;
        }
    }
    false
}

pub fn character_made(w: &mut BattleWorld) {
    w.spawns.characters_made += 1;
}

pub fn ghost_summon(
    w: &mut BattleWorld,
    area: EntityRef,
    row: &str,
    reference: Option<EntityRef>,
    x: i32,
    y: i32,
) {
    w.aoe(area).refuse_clones_spawn(&format!("summons {row}"));
    let data = spawned_row(w, row);
    if data.building
        || data.spawn_pathfind_speed != 0
        || data.on_starting_action.as_deref().is_some_and(|action| {
            !thrown(w.actions.as_deref().expect("the world is loaded").plays_effect(action))
        })
    {
        crate::refuse!(
            "{} summons {}, a building, a unit that paths to its point or one with a starting action, which is not modelled",
            crate::battle::spawn::spawn_host::name(w, area),
            row
        );
    }
    let (ax, ay) = (w.aoe(area).x, w.aoe(area).y);
    let at = spawn_placement::position(ax, ay, 0, 1, true, 0, &standing(w, data.collision_radius));
    let cx = inset(at[0], w.tile_map.width());
    let cy = inset(at[1], w.tile_map.height());
    let name = format!("{row}_{}", w.spawns.characters_made);
    let side = w.aoe(area).side;
    let level = packed_level::level(packed_level::pack(w.aoe(area).packed_level, &data.rarity));
    let child = character_entity::spawned(w, data.clone(), name, side, cx, cy, level);
    character_entity::start_deploying(w, child);
    entity_holder::add(w, child);
    let tick = w.tick;
    let (area_id, child_id) = (w.base_id(area), w.base_id(child));
    w.events.ghost_summon_made(tick, area_id, child_id);
    character_entity::take_summon_reference(w, child, reference);
    w.ch_mut(child).face_toward(x, y);
    character_entity::summon_reveal(w, child);
    let tick = w.tick;
    w.events.ghost_summon_spawned(tick, area_id, child_id);
}

pub fn inset(value: i32, cells: i32) -> i32 {
    value.max(CREATION_INSET).min(cells * CELL_UNITS - CREATION_INSET)
}

pub fn spawned_row(w: &BattleWorld, name: &str) -> Arc<UnitData> {
    let child = thrown(w.records().unit(name));
    if child.group_max_size > 0 {
        crate::refuse!(
            "spawning {} asks for a limit on its group, which is not established",
            name
        );
    }
    child
}

pub fn refuse_unestablished(
    w: &BattleWorld,
    source: EntityRef,
    arguments: &SpawnArguments,
    data: &Arc<UnitData>,
) {
    let character_row = w.as_we(source).filter(|e| e.is_character()).map(|e| e.data.clone());
    let refused = if arguments.morph {
        Some("a morph")
    } else if arguments.enemy {
        Some("a spawn for the other side")
    } else if arguments.radius != 0
        && character_row.as_ref().is_some_and(|row| row.death_spawn_min_radius != 0)
    {
        Some("a ring around a character whose row draws each child's radius")
    } else if arguments.radius != 0
        && character_row.as_ref().is_some_and(|row| row.spawn_attach)
        && !arguments.death_spawn
    {
        Some("a ring around a character whose row attaches its children")
    } else if data.spawn_pathfind_speed != 0 {
        Some("a unit that paths to its spawn point")
    } else if data.group_max_size > 0
        && !w.as_ch(source).is_some_and(|character| character.entity.data.name != data.name)
    {
        Some("a limit on its group")
    } else {
        None
    };
    if let Some(refused) = refused {
        crate::refuse!(
            "spawning {} asks for {}, which is not established",
            data.name,
            refused
        );
    }
}
