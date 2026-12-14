//! An action that heals its owner by its value, up to its over-heal cap.
use serde::Serialize;

use crate::battle::action::{action_holder, action_owner};
use crate::pathfinding::combat::healing;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::hit_queue::{ActionHealDue, QueuedHit};
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::functions::IntSupplier;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "Heal", rename_all = "camelCase")]
pub struct Heal {
    pub row: ActionRow,
    pub value: Option<IntSupplier>,
    pub max_over_heal_percent: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<HealBase>,
}

/// A 17.456 HealData: the amount is its BaseHealing plus the value, level-scaled unless LevelScaling is off
/// (libg 0x11277d8, called from the heal run 0x11a745c).
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealBase {
    pub healing: i32,
    pub level_scaling: bool,
}

impl Heal {
    pub fn new(row: ActionRow, value: Option<IntSupplier>, max_over_heal_percent: i32) -> Self {
        Heal {
            row,
            value,
            max_over_heal_percent,
            base: None,
        }
    }

    pub fn with_base(self, base: HealBase) -> Self {
        Heal { base: Some(base), ..self }
    }

    /// Levelled by the cause, else the owner (HealData natives).
    fn amount(&self, w: &mut BattleWorld, owner: EntityRef, cause: Option<EntityRef>) -> i32 {
        let Some(base) = self.base else {
            return self.value.as_ref().expect("a heal's value").get_as_int(w);
        };
        let raw = base.healing + self.value.as_ref().map_or(0, |v| v.get_as_int(w));
        if !base.level_scaling {
            return raw;
        }
        let from = cause.unwrap_or(owner);
        let (level, rarity) = (action_owner::action_packed_level(w, from), action_owner::action_rarity(w, from));
        level_scaling::scale(&ScalingGlobals::standard(), raw, level, ScalingMode::CardDamage, Some(&rarity))
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder)?;
        if action_owner::action_hit_points(w, owner).is_some() {
            let cause = instigator.and_then(|i| action_holder::owner(w, i));
            let amount = self.amount(w, owner, cause);
            let king_tower = action_owner::king_tower(w, owner);
            if w.hits.late_drain {
                let max_over_heal_percent = self.max_over_heal_percent;
                let due = ActionHealDue { owner, amount, max_over_heal_percent, king_tower };
                w.hits.queued_hits.push(QueuedHit::ActionHeal(due));
                return None;
            }
            let hp = action_owner::action_hit_points_mut(w, owner).expect("hit points");
            healing::heal(hp, amount, self.max_over_heal_percent, king_tower);
        }
        None
    }
}
