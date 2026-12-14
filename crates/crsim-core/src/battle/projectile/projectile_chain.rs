//! A chained cast's centre, radius and the ids its projectiles have hit. The chain's projectiles
//! share one, so it lives in `w.projectile_chains`, named by
//! `ProjectileChainRef`.

/// A chain's index in `BattleWorld::projectile_chains`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProjectileChainRef(pub u32);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectileChain {
    pub x: i32,
    pub y: i32,
    pub radius: i32,
    pub ring_points: bool,
    pub hit_ids: Vec<i32>,
}

impl ProjectileChain {
    pub fn new(x: i32, y: i32, radius: i32) -> Self {
        ProjectileChain {
            x,
            y,
            radius,
            ring_points: false,
            hit_ids: Vec::new(),
        }
    }

    pub fn mark_ring_points(&mut self) {
        self.ring_points = true;
    }
}
