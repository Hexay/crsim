//! SpawnHost's SpawnObject half, dispatched on the host's slot, and
//! `SpawnHostView`, an arena entity as the SpawnObject SpawnPerform reads.

use crate::battle::spawn::spawn_object::SpawnObject;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::pathfinding::grid_entities::EntityRef;

pub fn x(w: &BattleWorld, host: EntityRef) -> i32 {
    match w.slot(host) {
        Slot::Tower(t) => t.entity.x(),
        Slot::Character(c) => c.entity.x(),
        Slot::AreaEffect(a) => a.x,
        Slot::ActionOwner(o) => o.x,
        Slot::Projectile(p) => p.x,
    }
}

pub fn y(w: &BattleWorld, host: EntityRef) -> i32 {
    match w.slot(host) {
        Slot::Tower(t) => t.entity.y(),
        Slot::Character(c) => c.entity.y(),
        Slot::AreaEffect(a) => a.y,
        Slot::ActionOwner(o) => o.y,
        Slot::Projectile(p) => p.y,
    }
}

pub fn side(w: &BattleWorld, host: EntityRef) -> i32 {
    match w.slot(host) {
        Slot::Tower(t) => t.entity.side(),
        Slot::Character(c) => c.entity.side(),
        Slot::AreaEffect(a) => a.side,
        Slot::ActionOwner(o) => o.side,
        Slot::Projectile(p) => p.side,
    }
}

pub fn kind(w: &BattleWorld, host: EntityRef) -> i32 {
    match w.slot(host) {
        Slot::Tower(t) => t.entity.kind(),
        Slot::Character(c) => c.entity.kind(),
        Slot::AreaEffect(a) => a.kind(),
        Slot::ActionOwner(o) => o.kind(),
        Slot::Projectile(p) => p.kind(),
    }
}

pub fn is_character(w: &BattleWorld, host: EntityRef) -> bool {
    match w.slot(host) {
        Slot::Tower(t) => t.entity.is_character(),
        Slot::Character(c) => c.entity.is_character(),
        Slot::AreaEffect(a) => a.is_character(),
        Slot::ActionOwner(o) => o.is_character(),
        Slot::Projectile(p) => p.is_character(),
    }
}

pub fn prestige(w: &BattleWorld, host: EntityRef) -> i32 {
    match w.slot(host) {
        Slot::Tower(t) => t.entity.prestige(),
        Slot::Character(c) => c.entity.prestige(),
        Slot::AreaEffect(a) => a.prestige(),
        Slot::ActionOwner(o) => o.prestige(),
        Slot::Projectile(p) => p.prestige(),
    }
}

pub fn packed_level(w: &BattleWorld, host: EntityRef) -> i32 {
    match w.slot(host) {
        Slot::Tower(t) => t.entity.packed_level,
        Slot::Character(c) => c.entity.packed_level,
        Slot::AreaEffect(a) => a.packed_level,
        Slot::ActionOwner(o) => o.packed_level,
        Slot::Projectile(p) => p.packed_level,
    }
}

/// An arena entity's SpawnObject fields read at once, so a caller can hand
/// SpawnPerform the object while it keeps `&mut BattleWorld` for the expressions it evaluates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpawnObjectValues {
    pub x: i32,
    pub y: i32,
    pub side: i32,
    pub kind: i32,
    pub is_character: bool,
    pub prestige: i32,
    pub packed_level: i32,
    pub entity: Option<EntityRef>,
}

impl SpawnObjectValues {
    pub fn of(w: &BattleWorld, host: EntityRef) -> Self {
        SpawnObjectValues {
            x: x(w, host),
            y: y(w, host),
            side: side(w, host),
            kind: kind(w, host),
            is_character: is_character(w, host),
            prestige: prestige(w, host),
            packed_level: packed_level(w, host),
            entity: Some(host),
        }
    }
}

impl SpawnObject for SpawnObjectValues {
    fn x(&self) -> i32 {
        self.x
    }
    fn y(&self) -> i32 {
        self.y
    }
    fn side(&self) -> i32 {
        self.side
    }
    fn kind(&self) -> i32 {
        self.kind
    }
    fn is_character(&self) -> bool {
        self.is_character
    }
    fn prestige(&self) -> i32 {
        self.prestige
    }
    fn packed_level(&self) -> i32 {
        self.packed_level
    }
    fn entity(&self) -> Option<EntityRef> {
        self.entity
    }
}

pub struct SpawnHostView<'a> {
    pub w: &'a BattleWorld,
    pub host: EntityRef,
}

impl SpawnObject for SpawnHostView<'_> {
    fn x(&self) -> i32 {
        x(self.w, self.host)
    }

    fn y(&self) -> i32 {
        y(self.w, self.host)
    }

    fn side(&self) -> i32 {
        side(self.w, self.host)
    }

    fn kind(&self) -> i32 {
        kind(self.w, self.host)
    }

    fn is_character(&self) -> bool {
        is_character(self.w, self.host)
    }

    fn prestige(&self) -> i32 {
        prestige(self.w, self.host)
    }

    fn packed_level(&self) -> i32 {
        packed_level(self.w, self.host)
    }

    fn entity(&self) -> Option<EntityRef> {
        Some(self.host)
    }
}
