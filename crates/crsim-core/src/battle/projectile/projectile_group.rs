//! The projectiles of one volley that deflect as one and share their doomed ids. Its members
//! share one, so it lives in `w.projectile_groups`, named by
//! `ProjectileGroupRef`.

use crate::pathfinding::grid_entities::EntityRef;

/// A group's index in `BattleWorld::projectile_groups`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProjectileGroupRef(pub u32);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectileGroup {
    pub doomed: Vec<i32>,
    pub members: Vec<EntityRef>,
    pub deflects_as_one: bool,
}

impl ProjectileGroup {
    pub fn join(&mut self, projectile: EntityRef) {
        self.members.push(projectile);
    }

    pub fn leave(&mut self, projectile: EntityRef) {
        if let Some(i) = self.members.iter().position(|&m| m == projectile) {
            self.members.remove(i);
        }
    }

    pub fn members(&self) -> Vec<EntityRef> {
        self.members.clone()
    }

    pub fn first(&self) -> Option<EntityRef> {
        self.members.first().copied()
    }

    pub fn deflect_as_one(&mut self) {
        self.deflects_as_one = true;
    }

    pub fn doom(&mut self, id: i32) {
        if !self.doomed.contains(&id) {
            self.doomed.push(id);
        }
    }

    pub fn dooms(&self, id: i32) -> bool {
        self.doomed.contains(&id)
    }
}
