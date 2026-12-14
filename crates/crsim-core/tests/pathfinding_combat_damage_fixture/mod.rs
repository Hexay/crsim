//! Shared fixture for the damage-chain tests: one `DamageQueries` whose fields stand for each
//! test's overrides, recording the hit's count and subtraction in order.
#![allow(dead_code)]

use crsim_core::pathfinding::combat::damage_queries::DamageQueries;
use crsim_core::pathfinding::combat::hit_points::HitPoints;

pub struct Q {
    pub forbidden: bool,
    pub immune: bool,
    pub untouchable: bool,
    pub held: bool,
    pub ended: bool,
    pub tick: i32,
    pub attacker_percent: i32,
    pub crown_percent: i32,
    pub crown_tower: bool,
    /// `modifyDamage` answering a constant.
    pub modified: Option<i32>,
    pub extra: i32,
    /// "counted" per `hitCounted`, "taken N" per `hitPointsTaken`, in call order.
    pub events: Vec<String>,
}

impl Default for Q {
    fn default() -> Self {
        Q {
            forbidden: false,
            immune: false,
            untouchable: false,
            held: false,
            ended: false,
            tick: 0,
            attacker_percent: 100,
            crown_percent: 100,
            crown_tower: false,
            modified: None,
            extra: 0,
            events: Vec::new(),
        }
    }
}

impl DamageQueries for Q {
    fn damage_forbidden(&self) -> bool {
        self.forbidden
    }

    fn immune(&self) -> bool {
        self.immune
    }

    fn untouchable(&self) -> bool {
        self.untouchable
    }

    fn damage_held(&self) -> bool {
        self.held
    }

    fn battle_ended(&self) -> bool {
        self.ended
    }

    fn modify_damage(&mut self, damage: i32) -> i32 {
        self.modified.unwrap_or(damage)
    }

    fn extra_damage(&mut self) -> i32 {
        self.extra
    }

    fn attacker_damage_percent(&self) -> i32 {
        self.attacker_percent
    }

    fn attacker_crown_tower_percent(&self) -> i32 {
        self.crown_percent
    }

    fn crown_tower_target(&self) -> bool {
        self.crown_tower
    }

    fn hit_counted(&mut self) {
        self.events.push("counted".to_string());
    }

    fn hit_points_taken(&mut self, amount: i32) {
        self.events.push(format!("taken {amount}"));
    }

    fn battle_tick(&self) -> i32 {
        self.tick
    }
}

/// A 1000-maximum `HitPoints` with its hit points and shield set.
pub fn hit_points(current: i32, shield: i32) -> HitPoints {
    let mut hp = HitPoints::new(1000);
    hp.hit_points = current;
    hp.shield = shield;
    hp
}
