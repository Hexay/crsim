//! The switch's cases ActionInterval through ActionSetAttackSequenceIndex.

use crsim_tables::JNode;

use super::super::build::Build;
use super::super::fields::{bool, integer, integer_or, ints, text};
use super::copy_of;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::Action;
use crate::battle::action::flip_flop::FlipFlop;
use crate::battle::action::heal::{Heal, HealBase};
use crate::battle::action::interval::{Interval, NO_LIMIT};
use crate::battle::action::kill::Kill;
use crate::battle::action::morph::Morph;
use crate::battle::action::override_projectile_speed::OverrideProjectileSpeed;
use crate::battle::action::run_action_at_health::RunActionAtHealth;
use crate::battle::action::set_attack_sequence_index::SetAttackSequenceIndex;
use crate::battle::action::set_instant_hit::SetInstantHit;
use crate::battle::action::set_shield::SetShield;
use crate::battle::action::set_variable::{NO_VARIABLE, SetVariable};
use crate::battle::data::failure::{Built, Failure};

/// The HealData keys 17.456 heals set; only the inert {0, false} is played.
const HEAL_DATA: [&str; 2] = ["BaseHealing", "LevelScaling"];
impl Build<'_> {
    pub(in crate::battle::data::action_rows) fn interval(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let interval_ms = integer(f, "Interval")?;
        let start_counter_ms = integer(f, "StartCounterAt")?;
        let action = self.action(f.get("ActionToExecute"))?;
        let pause_mask = self.tags(f, "PauseTag")?;
        let owner_tags = self.binding.tags();
        let rate = self.interval_rate(f)?;
        let max_repetitions = integer_or(f, "MaxRepetitions", NO_LIMIT)?;
        Ok(Action::Interval(Interval::new(
            shared,
            interval_ms,
            start_counter_ms,
            action,
            pause_mask,
            Some(owner_tags),
            Some(rate),
            max_repetitions,
        )))
    }

    pub(in crate::battle::data::action_rows) fn flip_flop(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let condition = self.expression(f.get("Condition"))?;
        let activation_ms = integer(f, "ActivationTime")?;
        let deactivation_ms = integer(f, "DeactivationTime")?;
        let on_activated = self.action(f.get("OnActivatedAction"))?;
        let on_deactivated = self.action(f.get("OnDeactivatedAction"))?;
        Ok(Action::FlipFlop(FlipFlop::new(
            shared,
            condition,
            activation_ms,
            deactivation_ms,
            on_activated,
            on_deactivated,
        )))
    }

    pub(in crate::battle::data::action_rows) fn set_variable(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let value = self.expression(f.get("Value"))?;
        // `f.has`: a null Variable is read as its text, "null".
        let key = match f.get("Variable") {
            Some(v) => self.binding.variable_key(&v.as_text())?,
            None => NO_VARIABLE,
        };
        Ok(Action::SetVariable(SetVariable::new(shared, value, key)))
    }

    pub(in crate::battle::data::action_rows) fn override_projectile_speed(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let speed = self.expression(f.get("SpeedOverride"))?;
        Ok(Action::OverrideProjectileSpeed(
            OverrideProjectileSpeed::new(shared, speed),
        ))
    }

    pub(in crate::battle::data::action_rows) fn set_shield(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        Ok(Action::SetShield(SetShield::new(
            shared,
            integer(f, "ShieldPercent")?,
        )))
    }

    pub(in crate::battle::data::action_rows) fn set_instant_hit(
        &mut self,
        _name: &str,
        shared: ActionRow,
        _f: JNode<'_>,
    ) -> Built<Action> {
        Ok(Action::SetInstantHit(SetInstantHit::new(shared)))
    }

    pub(in crate::battle::data::action_rows) fn run_action_at_health(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let percentages = ints(f, "HealthPercentages")?;
        let actions = self.actions(f.get("Actions"))?;
        Ok(Action::RunActionAtHealth(RunActionAtHealth::new(
            shared,
            percentages,
            copy_of(actions),
        )))
    }

    pub(in crate::battle::data::action_rows) fn heal(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        // 17.456 renames Value to BaseValue beside a HealData.
        let (value, base_value) = (self.expression(f.get("Value"))?, self.expression(f.get("BaseValue"))?);
        if value.is_some() && base_value.is_some() {
            return Err(Failure::unsupported(format!("{name} sets both Value and BaseValue, which is not modelled")));
        }
        let value = value.or(base_value);
        let max_over_heal = integer(f, "MaxOverHealPercent")?;
        let Some(data) = f.get("HealData").filter(|d| !d.is_null()) else {
            return Ok(Action::Heal(Heal::new(shared, value, max_over_heal)));
        };
        // libg LogicHealData (loader 0x1127614): TowerHealing and MaxHealPercent have no row here; refused.
        if !data.field_names().all(|k| HEAL_DATA.contains(&k)) {
            return Err(Failure::unsupported(format!(
                "{name} heals by a HealData with columns besides BaseHealing and LevelScaling, which is not modelled"
            )));
        }
        let level_scaling = data.get(HEAL_DATA[1]).is_none_or(|v| v.is_null()) || bool(data, HEAL_DATA[1])?;
        let base = HealBase { healing: integer(data, HEAL_DATA[0])?, level_scaling };
        Ok(Action::Heal(Heal::new(shared, value, max_over_heal).with_base(base)))
    }

    pub(in crate::battle::data::action_rows) fn kill(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let on_kill = self.action(f.get("OnKillAction"))?;
        Ok(Action::Kill(Kill::new(shared, on_kill)))
    }

    pub(in crate::battle::data::action_rows) fn set_attack_sequence_index(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let index = integer(f, "AttackIndex")?;
        let even_if_disabled = bool(f, "SetEvenIfCombatDisabled")?;
        let reset_real_hit = bool(f, "ResetRealHitStarted")?;
        Ok(Action::SetAttackSequenceIndex(SetAttackSequenceIndex::new(
            shared,
            index,
            even_if_disabled,
            reset_real_hit,
        )))
    }

    pub(in crate::battle::data::action_rows) fn morph(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let kind = text(f, "MorphType", "NoMorphType")?;
        if kind != "CharacterType" {
            return Err(Failure::unsupported(format!("{name} morphs as {kind}, not modelled")));
        }
        let data = text(f, "MorphData", "")?;
        self.records().unit(&data)?;
        Ok(Action::Morph(Morph::new(shared, data)))
    }
}
