//! The buffs an entity carries (`WorldEntity.buffs`, component slot 3): the list, the scales its
//! rows make, and (in children) the apply, removals and the visit. Split: buff_component/apply.rs
//! holds apply and hand-over, removals.rs copy, removals and hooks, buff_component/visit.rs the
//! visit, damage and heal over time, the row statics, damageReduction and spawnRate.
//! Instance args of the free fns are copies or taken-out instances, never a borrow of `w`.
//! Gotcha: the visit is not taken out of its entity; a buff hit's damage entry reads the carrier's
//! buffs again (damageReduction), so the free fns reach `w.we_mut(me).buffs` afresh each time.
//! Gotcha: instances are removed by identity, here by their unique `key`.

mod apply;
mod removals;
#[cfg(test)]
mod tests;
mod visit;

pub use apply::*;
pub use removals::*;
pub use visit::*;

use std::collections::BTreeMap;

use crate::battle::action::action_ref::ActionRef;
use crate::battle::expression::expression::Expression;
use crate::pathfinding::math::fixed_math;

use super::buff_data::BuffData;
use super::buff_instance::BuffInstance;

pub const SLOT: i32 = 3;
pub const STEP_MS: i32 = 50;
pub const PERCENT: i32 = 100;

#[derive(Clone, Debug, Default)]
pub struct BuffComponent {
    pub items: Vec<BuffInstance>,
    pub invisible_count: i32,
    /// The built hook rows by action name (lookup only).
    pub hook_rows: BTreeMap<String, ActionRef>,
    /// The compiled AliveIfTrue conditions by text (lookup only).
    pub life_conditions: BTreeMap<String, Expression>,
}

impl BuffComponent {
    pub fn index(&self) -> i32 {
        SLOT
    }

    pub fn carries(&self, buff: &str) -> bool {
        self.items.iter().any(|i| i.buff.name == buff)
    }

    pub fn tags(&self) -> i64 {
        let mut tags = 0;
        for instance in &self.items {
            tags |= instance.buff.game_tags_to_set;
        }
        tags
    }

    pub fn removes_on_attack(&self) -> bool {
        self.items.iter().any(|i| i.buff.remove_on_attack)
    }

    pub fn override_projectile(&self) -> Option<&str> {
        self.items.iter().find_map(|i| i.buff.override_projectile.as_deref())
    }

    pub fn damage_percent(&self) -> i32 {
        self.fold_percents(|b| b.damage_multiplier)
    }

    pub fn crown_tower_damage_percent(&self) -> i32 {
        self.fold_percents(|b| b.character_crown_tower_damage_percent)
    }

    fn fold_percents(&self, column: impl Fn(&BuffData) -> i32) -> i32 {
        let mut up = PERCENT;
        let mut down = PERCENT;
        for instance in &self.items {
            let value = column(&instance.buff);
            if value < 1 {
                continue;
            }
            if value > PERCENT {
                up = up.max(value);
            } else if value < PERCENT {
                down = down.min(value);
            }
        }
        fixed_math::div_or_zero(down * up, PERCENT)
    }

    pub fn pulls(&self) -> bool {
        self.items.iter().any(|i| i.buff.attracts())
    }

    pub fn ignores_push_back(&self) -> bool {
        self.items.iter().any(|i| i.buff.ignore_push_back)
    }

    pub fn speed(&self, base: i32) -> i32 {
        self.scale(|b| b.speed_multiplier, base)
    }

    pub fn hit_speed(&self, base: i32) -> i32 {
        self.scale(|b| b.hit_speed_multiplier, base)
    }

    pub fn spawn_speed(&self, base: i32) -> i32 {
        self.scale(|b| b.spawn_speed_multiplier, base)
    }

    pub fn override_charge_range(&self) -> i32 {
        for instance in &self.items {
            if instance.buff.override_charge_range != 0 {
                return instance.buff.override_charge_range;
            }
        }
        0
    }

    pub fn speed_percents(&self) -> Vec<i32> {
        self.items.iter().map(|i| i.buff.speed_multiplier).collect()
    }

    /// `spawnRate()` past its no-spawn-timer tag test, which `spawn_rate(w, me)` makes.
    pub fn spawn_rate_of_rows(&self) -> i32 {
        let [boost, slow] = self.extremes(|b| b.spawn_speed_multiplier);
        fixed_math::div_or_zero(keep(slow) * boost, PERCENT)
    }

    fn scale(&self, column: impl Fn(&BuffData) -> i32, base: i32) -> i32 {
        let [boost, slow] = self.extremes(column);
        fixed_math::div_or_zero(fixed_math::div_or_zero(boost * base, PERCENT) * keep(slow), PERCENT)
    }

    fn extremes(&self, column: impl Fn(&BuffData) -> i32) -> [i32; 2] {
        let mut boost = PERCENT;
        let mut slow = 0;
        for instance in &self.items {
            let value = column(&instance.buff);
            if value >= 1 {
                boost = boost.max(value);
            } else if value < 0 {
                slow = slow.max(-value);
            }
        }
        [boost, slow]
    }
}

fn keep(slow: i32) -> i32 {
    (PERCENT - slow).clamp(0, PERCENT)
}
