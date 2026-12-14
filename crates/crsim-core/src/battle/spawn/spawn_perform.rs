//! A spawn row's arguments and the calls after its spawn, from the row and its source.

use std::fmt;

use super::spawn_arguments::SpawnArguments;
use super::spawn_object::SpawnObject;
use super::spawn_row::SpawnRow;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::functions::IntSupplier;
use crate::battle::battle_entity::{KIND_AREA_EFFECT, KIND_CHARACTER};
use crate::pathfinding::grid::tile_map::CELL_UNITS;

pub const HALF_TILE: i32 = CELL_UNITS;

/// The search that moves a point to where a building could stand; `place` answers `{x, y}`.
pub trait PlacementSearch {
    fn place(&mut self, x: i32, y: i32) -> Vec<i32>;
}

impl<F: FnMut(i32, i32) -> Vec<i32>> PlacementSearch for F {
    fn place(&mut self, x: i32, y: i32) -> Vec<i32> {
        self(x, y)
    }
}

/// What `arguments` reaches beyond the row and its objects, as one host so the world
/// is borrowed once: the placement search and the row's position expressions.
pub trait PerformWorld {
    fn place(&mut self, x: i32, y: i32) -> Vec<i32>;
    fn get_as_int(&mut self, expression: &IntSupplier) -> i32;
}

/// A call the perform makes on a child after the spawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AfterSpawnKind {
    #[default]
    Schedule,
    GroupLink,
    Champion,
    Clone,
}

impl AfterSpawnKind {
    pub fn label(self) -> &'static str {
        match self {
            AfterSpawnKind::Schedule => "schedule",
            AfterSpawnKind::GroupLink => "group_link",
            AfterSpawnKind::Champion => "champion",
            AfterSpawnKind::Clone => "clone",
        }
    }

    /// The kind's upper-case name.
    pub fn upper_name(self) -> &'static str {
        match self {
            AfterSpawnKind::Schedule => "SCHEDULE",
            AfterSpawnKind::GroupLink => "GROUP_LINK",
            AfterSpawnKind::Champion => "CHAMPION",
            AfterSpawnKind::Clone => "CLONE",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AfterSpawnCall {
    pub kind: AfterSpawnKind,
    pub child: i32,
}

/// `AfterSpawnCall[kind=.., child=..]`.
impl fmt::Display for AfterSpawnCall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AfterSpawnCall[kind={}, child={}]", self.kind.upper_name(), self.child)
    }
}

/// `me` is the row's action,
/// whose tree holds `actionToRunOnSpawned`; `world` stands in for `placement` and the expressions.
pub fn arguments(
    me: ActionRef,
    row: &SpawnRow,
    owner: &dyn SpawnObject,
    instigator: Option<&dyn SpawnObject>,
    has_target: bool,
    two_versus_two: bool,
    world: &mut dyn PerformWorld,
) -> SpawnArguments {
    let source = if row.parent_go_as_source { Some(owner) } else { instigator };
    let configuration = match &row.spawn_data_clone {
        Some(clone) if row.spawn_as_clone => clone.clone(),
        _ => row.spawn_data.clone(),
    };
    let mut x = if row.to_location {
        location_x(row, source, two_versus_two, world)
    } else {
        npe(source).x()
    };
    let mut y = if row.to_location {
        location_y(row, source, two_versus_two, world)
    } else {
        npe(source).y()
    };
    let sign = if side_flag(owner, two_versus_two) != 0 { -1 } else { 1 };
    x += sign * row.offset_x;
    y += sign * row.offset_y;
    if row.validate_placement_as_building {
        let placed = world.place(x, y);
        x = placed[0];
        y = placed[1];
    }
    let action = if row.share_context && has_target {
        None
    } else {
        row.action_to_run_on_spawned.map(|id| me.sibling(id))
    };
    let mut prestige = 0;
    if row.inherit_prestige_from_parent
        && (owner.kind() == KIND_CHARACTER || owner.kind() == KIND_AREA_EFFECT)
    {
        prestige = owner.prestige();
    }
    SpawnArguments {
        configuration,
        x,
        y,
        count: row.count,
        source: source.and_then(|s| s.entity()),
        no_offset: row.count == 1,
        radius: row.spawn_radius,
        deploy_time_ms: row.deploy_time_ms,
        morph: row.use_morph,
        const_priority: row.is_spawn_const_priority,
        death_spawn: row.is_death_spawn,
        ignore_effects: row.ignore_effects,
        enemy: row.is_enemy,
        level: row.spawn_level_index,
        use_deploy: row.use_deploy,
        action,
        spawn_pushback: row.spawn_pushback,
        prestige,
    }
}

fn npe(source: Option<&dyn SpawnObject>) -> &dyn SpawnObject {
    source.expect("NullPointer: the spawn has no source")
}

pub fn after_spawn(
    row: &SpawnRow,
    source: Option<&dyn SpawnObject>,
    has_target: bool,
    champion: bool,
    children: i32,
) -> Vec<AfterSpawnCall> {
    let mut calls = Vec::new();
    if has_target && row.share_context && row.action_to_run_on_spawned.is_some() {
        add_each(&mut calls, AfterSpawnKind::Schedule, children);
    }
    if let Some(source) = source
        && row.add_to_source_group
        && source.kind() == KIND_CHARACTER
        && source.is_character()
    {
        add_each(&mut calls, AfterSpawnKind::GroupLink, children);
    }
    if champion {
        add_each(&mut calls, AfterSpawnKind::Champion, children);
    }
    if row.spawn_as_clone {
        add_each(&mut calls, AfterSpawnKind::Clone, children);
    }
    calls
}

#[allow(clippy::ptr_arg)] // it appends
pub fn add_each(calls: &mut Vec<AfterSpawnCall>, kind: AfterSpawnKind, children: i32) {
    for child in 0..children {
        calls.push(AfterSpawnCall { kind, child });
    }
}

pub fn side_flag(source: &dyn SpawnObject, two_versus_two: bool) -> i32 {
    if two_versus_two { source.side() & 1 } else { source.side() }
}

pub fn location_x(
    row: &SpawnRow,
    source: Option<&dyn SpawnObject>,
    two_versus_two: bool,
    world: &mut dyn PerformWorld,
) -> i32 {
    let expression = || row.x_position_expression.as_ref().map(|e| world.get_as_int(e));
    let reference = || (npe(source).x(), side_flag(npe(source), two_versus_two));
    located_x([row.absolute_x, row.relative_x, row.mirrored_x], expression, reference)
}

pub fn location_y(
    row: &SpawnRow,
    source: Option<&dyn SpawnObject>,
    two_versus_two: bool,
    world: &mut dyn PerformWorld,
) -> i32 {
    let expression = || row.y_position_expression.as_ref().map(|e| world.get_as_int(e));
    let reference = || (npe(source).y(), side_flag(npe(source), two_versus_two));
    located_y([row.absolute_y, row.relative_y, row.mirrored_y], expression, reference)
}

/// ActionSpawnToLocation's start x (libg 0x11c5314) from [Absolute, Relative, Mirrored]: each in
/// half tiles, Relative turned by the reference's side flag; `reference` is (x, side flag).
pub fn located_x(
    [absolute, relative, mirrored]: [i32; 3],
    expression: impl FnOnce() -> Option<i32>,
    reference: impl Fn() -> (i32, i32),
) -> i32 {
    if absolute != 0 {
        return absolute * HALF_TILE;
    }
    if relative != 0 {
        let (x, flag) = reference();
        return relative * if flag != 0 { HALF_TILE } else { -HALF_TILE } + x;
    }
    if let Some(x) = expression() {
        return x;
    }
    if mirrored != 0 {
        return mirrored * HALF_TILE + reference().0;
    }
    reference().0
}

/// The start y (libg 0x11c540c): as `located_x`, Mirrored turned by the side flag too.
pub fn located_y(
    [absolute, relative, mirrored]: [i32; 3],
    expression: impl FnOnce() -> Option<i32>,
    reference: impl Fn() -> (i32, i32),
) -> i32 {
    if absolute != 0 {
        return absolute * HALF_TILE;
    }
    let step = |flag: i32| if flag != 0 { -HALF_TILE } else { HALF_TILE };
    if relative != 0 {
        let (y, flag) = reference();
        return relative * step(flag) + y;
    }
    if let Some(y) = expression() {
        return y;
    }
    if mirrored != 0 {
        let (y, flag) = reference();
        return mirrored * step(flag) + y;
    }
    reference().0
}
