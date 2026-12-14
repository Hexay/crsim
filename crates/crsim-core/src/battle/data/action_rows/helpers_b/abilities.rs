//! Build.megaMinionHeroAbility, targetIndicatorAttack, taunt, buffName, lumberjackGhostWait and
//! counter.

use crsim_tables::JNode;

use super::listed;
use crate::battle::action::action_context::key;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::Action;
use crate::battle::action::counter::{Counter, CounterColumns};
use crate::battle::action::lumberjack_ghost_wait::{
    LumberjackGhostWait, LumberjackGhostWaitColumns,
};
use crate::battle::action::mega_minion_hero_ability::{
    DEFAULT_ACTIVE_KEY, DEFAULT_ORIGIN_X_KEY, DEFAULT_ORIGIN_Y_KEY, MegaMinionHeroAbility,
    MegaMinionHeroAbilityColumns,
};
use crate::battle::action::target_indicator_attack::{
    TargetIndicatorAttack, TargetIndicatorAttackColumns,
};
use crate::battle::action::taunt::Taunt;
use crate::battle::data::action_rows::build::Build;
use crate::battle::data::action_rows::fields::{
    bool, bool_or, integer, integer_or, row_name, sets, text,
};
use crate::battle::data::failure::{Built, Failure};

impl Build<'_> {
    pub(in super::super) fn mega_minion_hero_ability(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let Some(mark) = row_name(f.get("ActionToGetTargetFrom")) else {
            return Err(Failure::unsupported(format!(
                "{name} reads no mark, which is not modelled"
            )));
        };
        let columns = MegaMinionHeroAbilityColumns {
            mark_row: mark,
            action_to_execute: row_name(f.get("ActionToExecute")),
            no_target_on_deploy: self.action(f.get("NoTargetOnDeployAction"))?,
            has_target_on_deploy: self.action(f.get("HasTargetOnDeployAction"))?,
            return_to_origin: bool(f, "ReturnToOrigin")?,
            return_on_target_death: bool(f, "ReturnOnTargetDeath")?,
            return_delay_ms: integer(f, "ReturnDelay")?,
            return_warp_row: row_name(f.get("ReturnWarpAction")),
            active_key: key(&text(f, "WarpWindowActiveKey", DEFAULT_ACTIVE_KEY)?),
            origin_x_key: key(&text(f, "WarpWindowOriginXKey", DEFAULT_ORIGIN_X_KEY)?),
            origin_y_key: key(&text(f, "WarpWindowOriginYKey", DEFAULT_ORIGIN_Y_KEY)?),
        };
        Ok(Action::MegaMinionHeroAbility(MegaMinionHeroAbility::new(
            shared, columns,
        )))
    }

    pub(in super::super) fn target_indicator_attack(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        for column in [
            "TargetIndicatorDelay",
            "Singleton",
            "NextAction",
            "GameTagsToSet",
            "ExecuteIfTrue",
            "ActionPausedIfTrue",
            "ForceStopIfTrue",
        ] {
            if sets(f, column) {
                return Err(Failure::unsupported(format!(
                    "{name} is a target indicator attack that sets {column}, which is not modelled"
                )));
            }
        }
        if integer(f, "AttackDelay")? < 0 || integer(f, "MinimumRange")? < 1 {
            return Err(Failure::unsupported(format!(
                "{name} is a target indicator attack that sets a negative AttackDelay or a MinimumRange below 1, which is not modelled"
            )));
        }
        if text(f, "TargetFilter", "")?.is_empty() {
            return Err(Failure::unsupported(format!(
                "{name} is a target indicator attack without a filter, which is not modelled"
            )));
        }
        let signal = text(f, "TargetAoE", "")?;
        let signal_data = self.records().area_effect(&signal)?;
        if signal_data.follows_parent || !signal_data.unmodelled_columns.is_empty() {
            return Err(Failure::unsupported(format!(
                "{name} marks its target with {signal}, which follows something or sets columns not modelled"
            )));
        }
        let projectile = self.records().projectile(&text(f, "Projectile", "")?)?;
        if projectile.homing
            || projectile.homing_time_ms >= 1
            || projectile.pingpong_visual_time_ms >= 1
            || projectile.drag_back_speed >= 1
            || projectile.random_delay_ms >= 1
            || !projectile.unmodelled_columns.is_empty()
        {
            return Err(Failure::unsupported(format!(
                "{name} shoots {}, which homes, comes back, waits or sets columns not modelled",
                projectile.name
            )));
        }
        let columns = TargetIndicatorAttackColumns {
            load_time_ms: integer(f, "LoadTime")?,
            attack_delay_ms: integer(f, "AttackDelay")?,
            attack_cooldown_ms: integer(f, "AttackCooldown")?,
            range: integer(f, "Range")?,
            minimum_range: integer(f, "MinimumRange")?,
            target_filter: self.records().filter(&f.path("TargetFilter").as_text())?,
            target_aoe: signal,
            projectile: projectile.name.clone(),
            projectile_start_z: integer(f, "ProjectileStartZ")?,
            look_offset: integer(f, "ProjectileOffsetToCharacterLookDirection")?,
            stop_tags: self.tags(f, "GameTagsToSetToStopTargetIndication")?,
            target_start_indication_action: self.action(f.get("TargetStartIndicationAction"))?,
            on_projectile_shoot_action: self.action(f.get("OnProjectileShootAction"))?,
        };
        Ok(Action::TargetIndicatorAttack(TargetIndicatorAttack::new(
            shared, columns,
        )))
    }

    pub(in super::super) fn taunt(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let valid = self.buff_name(name, f, "ValidTargetBuff")?;
        let invalid = self.buff_name(name, f, "InvalidTargetBuff")?;
        let crown = self.buff_name(name, f, "CrownTowerBuff")?;
        Ok(Action::Taunt(Taunt {
            row: shared,
            resets_on_distance: bool_or(f, "ResetsOnDistance", true)?,
            reset_on_expiration: bool_or(f, "ResetOnExpiration", true)?,
            allow_building_retargeting: bool(f, "AllowBuildingRetargeting")?,
            falloff_delay_ms: integer(f, "FalloffDelay")?,
            valid_duration_ms: integer(f, "ValidDuration")?,
            valid_target_buff: valid,
            invalid_duration_ms: integer(f, "InvalidDuration")?,
            invalid_target_buff: invalid,
            crown_tower_duration_ms: integer(f, "CrownTowerDuration")?,
            crown_tower_buff: crown,
            remove_buff_on_death: bool_or(f, "RemoveBuffOnDeath", true)?,
        }))
    }

    /// A buff a taunt row names, or None for none; one setting a column not modelled is refused.
    fn buff_name(&self, name: &str, f: JNode<'_>, column: &str) -> Built<Option<String>> {
        let buff = f.has_non_null(column).then(|| f.path(column).as_text());
        if let Some(buff) = &buff {
            let unmodelled = &self.records().buff(buff)?.unmodelled_columns;
            if !unmodelled.is_empty() {
                return Err(Failure::unsupported(format!(
                    "{name} taunts with {buff}, which sets columns not modelled: {}",
                    listed(unmodelled)
                )));
            }
        }
        Ok(buff)
    }

    pub(in super::super) fn lumberjack_ghost_wait(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let _ = name;
        let consider = f
            .has("BuffToConsider")
            .then(|| f.path("BuffToConsider").as_text());
        let over = f
            .has("BuffOverride")
            .then(|| f.path("BuffOverride").as_text());
        for buff in [&consider, &over].into_iter().flatten() {
            self.records().buff(buff)?;
        }
        let columns = LumberjackGhostWaitColumns {
            buff_to_consider: consider,
            buff_override: over,
            action_to_execute: self.action(f.get("ActionToExecute"))?,
            delay_ms: integer(f, "Delay")?,
            portal_timer_ms: integer(f, "PortalTimer")?,
            on_about_to_die: self.action(f.get("OnAboutToDieAction"))?,
        };
        Ok(Action::LumberjackGhostWait(LumberjackGhostWait::new(
            shared, columns,
        )))
    }

    pub(in super::super) fn counter(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        if bool(f, "CounterProjectiles")? {
            return Err(Failure::unsupported(format!(
                "{name} sets CounterProjectiles, which is not modelled"
            )));
        }
        let damage_key = text(f, "DamageKey", "")?;
        let included = text(f, "IncludedFilter", "")?;
        let columns = CounterColumns {
            duration_ms: integer_or(f, "Duration", 0)?,
            cooldown_ms: integer_or(f, "Cooldown", 0)?,
            trigger_count: integer_or(f, "TriggerCount", 0)?,
            self_action: self.action(f.get("SelfAction"))?,
            instigator_action: self.action(f.get("InstigatorAction"))?,
            damage_key: if damage_key.is_empty() {
                0
            } else {
                key(&damage_key)
            },
            defense_scalar: integer_or(f, "DefenseScalar", 100)?,
            included_filter: if included.is_empty() {
                None
            } else {
                Some(self.records().filter(&included)?)
            },
            attacker_range_threshold: integer_or(f, "AttackerRangeThreshold", 1800)?,
            counter_flying: bool(f, "CounterFlying")?,
            deploy_active: bool(f, "DeployActive")?,
            reaction: false,
        };
        Ok(Action::Counter(Counter::new(shared, columns)))
    }

    /// 17.456 ActionDamageReaction (libg loader 0x119c5f4): a counter's run on every hit (counter.rs
    /// `reaction_heard`).
    pub(in super::super) fn damage_reaction(&mut self, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        let columns = CounterColumns {
            duration_ms: integer_or(f, "Duration", 0)?,
            cooldown_ms: 0,
            trigger_count: 0,
            self_action: self.action(f.get("SelfAction"))?,
            instigator_action: self.action(f.get("InstigatorAction"))?,
            damage_key: 0,
            defense_scalar: 100,
            included_filter: None,
            attacker_range_threshold: 0,
            counter_flying: true,
            deploy_active: false,
            reaction: true,
        };
        Ok(Action::Counter(Counter::new(shared, columns)))
    }
}
