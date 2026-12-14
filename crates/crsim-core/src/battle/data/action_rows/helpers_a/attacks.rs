//! ActionRows: chainProjectileAttack, hunterNetAttack, collectFriends, chefCooking and
//! giantBufferBuff.

use std::collections::BTreeMap;

use crsim_tables::JNode;

use super::super::build::Build;
use super::super::fields::{bool_or, integer, integer_or, ints, sets, text};
use super::present_text;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::Action;
use crate::battle::action::{
    chain_projectile_attack, chef_cooking, collect_friends, giant_buffer_buff, hunter_net_attack,
};
use crate::battle::data::failure::{Built, Failure};

impl Build<'_> {
    /// A chain projectile attack's columns, each with the loader's default; a row without a
    /// projectile or a filter is refused.
    pub(in super::super) fn chain_projectile_attack(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let projectiles: Vec<String> = f
            .path("Projectiles")
            .elements()
            .map(|v| v.as_text())
            .collect();
        let mut filters = Vec::new();
        for value in f.path("ChainTargets").elements() {
            filters.push(self.records().filter(&value.as_text())?);
        }
        if projectiles.is_empty() || filters.is_empty() {
            return Err(Failure::unsupported(format!(
                "{name} chains with no projectile or no filter, which is not modelled"
            )));
        }
        let columns = chain_projectile_attack::Columns {
            projectiles,
            chain_range: integer(f, "ChainRange")?,
            chain_targets: filters,
            max_chain_length: integer_or(f, "MaxChainLength", -1)?,
            repeat_targets: bool_or(f, "RepeatTargets", true)?,
            deprioritize_repeat_targets: bool_or(f, "DeprioritizeRepeatTargets", false)?,
            max_remembered: integer_or(f, "MaximumTargetsToRememberForRepeatChecks", -1)?,
            max_time_ms: integer_or(f, "MaxTime", -1)?,
            chain_delays_ms: ints(f, "ChainDelays")?,
        };
        Ok(Action::ChainProjectileAttack(
            chain_projectile_attack::ChainProjectileAttack::new(shared, columns),
        ))
    }

    /// A net attack's columns, each with the loader's default. Refused: a MinRange of 1 or more,
    /// an ActionOnPrepareShot, and a row without a filter or a projectile.
    pub(in super::super) fn hunter_net_attack(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        if integer_or(f, "MinRange", 100)? >= 1 {
            return Err(Failure::unsupported(format!(
                "{name} is a net attack with a MinRange of 1 or more, which is not modelled"
            )));
        }
        if sets(f, "ActionOnPrepareShot") {
            return Err(Failure::unsupported(format!(
                "{name} is a net attack that sets ActionOnPrepareShot, which is not modelled"
            )));
        }
        if text(f, "TargetFilter", "")?.is_empty() || text(f, "Projectile", "")?.is_empty() {
            return Err(Failure::unsupported(format!(
                "{name} is a net attack without a filter or a projectile, which is not modelled"
            )));
        }
        let columns = hunter_net_attack::Columns {
            cooldown_ms: integer_or(f, "Cooldown", 4000)?,
            initial_cooldown_ms: integer_or(f, "InitialCooldown", 0)?,
            range: integer_or(f, "Range", 2000)?,
            projectile: self
                .records()
                .projectile(&present_text(f, "Projectile"))?
                .name
                .clone(),
            projectile_start_z: integer_or(f, "ProjectileStartZ", 1000)?,
            projectile_start_extra_radius: integer_or(f, "ProjectileStartExtraRadius", 0)?,
            target_filter: self.records().filter(&present_text(f, "TargetFilter"))?,
            trap_cast_time_ms: integer_or(f, "TrapCastTime", 0)?,
            forbid_if_attack_within_ms: integer_or(f, "ForbidNetShotIfAttackWithin", 200)?,
            forbid_if_attacked_in_ms: integer_or(f, "ForbidNetShotIfAttackedIn", 200)?,
            on_cooldown_ready: self.action(f.get("ActionOnCooldownReady"))?,
            on_shot: self.action(f.get("ActionOnShot"))?,
        };
        Ok(Action::HunterNetAttack(
            hunter_net_attack::HunterNetAttack::new(shared, columns),
        ))
    }

    /// A friend collector's columns; one that unbuffs a friend beyond a distance is refused.
    pub(in super::super) fn collect_friends(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        if integer(f, "DistanceToUnbuff")? != 0
            && self.action(f.get("ActionWhenUnitBuffed"))?.is_some()
        {
            return Err(Failure::unsupported(format!(
                "{name} unbuffs a friend beyond a distance, which is not modelled"
            )));
        }
        let columns = collect_friends::Columns {
            cooldown_ms: integer(f, "Cooldown")?,
            max_friendly_troops: integer(f, "MaxFriendlyTroops")?,
            target_filter: self.records().filter(&present_text(f, "TargetFilter"))?,
            distance_to_get_targets: integer(f, "DistanceToGetTargets")?,
            distance_to_buff: integer(f, "DistanceToBuff")?,
            distance_to_unbuff: integer(f, "DistanceToUnbuff")?,
            use_ability: bool_or(f, "UseAbility", true)?,
            buff_delay_ms: integer(f, "BuffDelay")?,
            on_buff_action: self.action(f.get("OnBuffAction"))?,
            on_target_buff_action: self.action(f.get("OnTargetBuffAction"))?,
            projectile: self.records().projectile(&present_text(f, "Projectile"))?,
        };
        Ok(Action::CollectFriends(
            collect_friends::CollectFriends::new(shared, columns),
        ))
    }

    /// The Royal Chef's cooking columns, each with the loader's default.
    pub(in super::super) fn chef_cooking(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let columns = chef_cooking::Columns {
            start_cooking_delay_ms: integer_or(f, "StartCookingDelay", 0)?,
            contribution_needed: integer_or(f, "ContributionNeeded", 1000)?,
            contribution_baseline: integer_or(f, "ContributionBaseline", 22)?,
            contribution_idle: integer_or(f, "ContributionIdle", 22)?,
            contribution_attacking: integer_or(f, "ContributionAttacking", 11)?,
            contribution_destroyed: integer_or(f, "ContributionDestroyed", 8)?,
            target_filter: if f.has_non_null("TargetFilter") {
                Some(self.records().filter(&present_text(f, "TargetFilter"))?)
            } else {
                None
            },
            min_current_hp_threshold: integer_or(f, "MinCurrentHpThreshold", 0)?,
            min_current_hp_percentage: integer_or(f, "MinCurrentHpPercentageThreshold", 0)?,
            min_max_hp_threshold: integer_or(f, "MinMaxHpThreshold", 0)?,
            deprioritize_buffed: bool_or(f, "DeprioritizeBuffed", false)?,
            buff_projectile: self
                .records()
                .projectile(&present_text(f, "BuffProjectile"))?,
            pancake_throw_delay_ms: integer_or(f, "PancakeThrowDelay", 300)?,
            pancake_start_offset: integer_or(f, "PancakeStartOffset", 0)?,
            pancake_throw_delay_threshold_ms: integer_or(f, "PancakeThrowDelayTreshold", 200)?,
            wait_pancake_throw_after_attack_ms: integer_or(
                f,
                "WaitPancakeThrowAfterAttackTime",
                200,
            )?,
            finish_when_both_towers_lost: bool_or(f, "FinishWhenBothTowersLost", true)?,
        };
        Ok(Action::ChefCooking(chef_cooking::ChefCooking::new(
            shared, columns,
        )))
    }

    /// A hit-enchanting buff's columns. Its multipliers are keyed by a character or building row,
    /// else a projectile row; a name that is neither is dropped.
    pub(in super::super) fn giant_buffer_buff(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let mut characters = BTreeMap::new();
        let mut projectiles = BTreeMap::new();
        let names = f.path("DamageMultiplierPerUnitNames");
        let values = ints(f, "DamageMultiplierPerUnitValues")?;
        let mut i = 0;
        while i < names.size() && i < values.len() {
            let unit = names
                .get_index(i)
                .expect("NullPointer: DamageMultiplierPerUnitNames is not a list")
                .as_text();
            if self.records().unit_global_id(&unit)?.is_some() {
                characters.insert(unit, values[i]);
            } else if self.tables().table("projectiles")?.has(&unit) {
                projectiles.insert(unit, values[i]);
            }
            i += 1;
        }
        let columns = giant_buffer_buff::Columns {
            attack_amount: integer(f, "AttackAmount")?,
            attack_amount_action: self.action(f.get("AttackAmountAction"))?,
            on_finished_action: self.action(f.get("OnFinishedAction"))?,
            added_damage: integer(f, "AddedDamage")?,
            added_crown_tower_damage: integer(f, "AddedCrownTowerDamage")?,
            finish_if_instigator_dies_ms: integer(f, "FinishIfInstigatorDies")?,
            instigator_depth: integer(f, "InstigatorDepth")?,
            character_multipliers: characters,
            projectile_multipliers: projectiles,
        };
        Ok(Action::GiantBufferBuff(
            giant_buffer_buff::GiantBufferBuff::new(shared, columns),
        ))
    }
}
