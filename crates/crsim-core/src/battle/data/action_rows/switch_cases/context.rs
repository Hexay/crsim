//! The switch's cases ActionGroup through ActionEnabbleHPBarConditionForDuration.

use crsim_tables::JNode;

use super::super::build::{Build, first};
use super::super::fields::{bool, integer, integer_or, ints, row_name, text};
use super::copy_of;
use crate::battle::action::action_context;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::Action;
use crate::battle::action::blackboard_set_int::BlackboardSetInt;
use crate::battle::action::context_to_variable::ContextToVariable;
use crate::battle::action::filter::Filter;
use crate::battle::action::functions::IntSupplier;
use crate::battle::action::group::{Group, context_mode};
use crate::battle::action::run_action_on_shooter::RunActionOnShooter;
use crate::battle::action::run_on_instigator::RunOnInstigator;
use crate::battle::action::select::Select;
use crate::battle::action::set_target_from_context::SetTargetFromContext;
use crate::battle::action::set_variable::NO_VARIABLE;
use crate::battle::action::wait_to_activate::WaitToActivate;
use crate::battle::action::with_duration::WithDuration;
use crate::battle::action::write_instigator_info_to_context::{
    WriteInstigatorInfoToContext, context_key,
};
use crate::battle::action::add_game_object_to_context_list::AddGameObjectToContextList;
use crate::battle::data::failure::{Built, Failure};

impl Build<'_> {
    pub(in crate::battle::data::action_rows) fn group(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let parts = self.actions(f.get("SubActions"))?;
        let delays = ints(f, "SubActionsDelay")?;
        let mode = context_mode(&text(f, "ContextMode", "None")?);
        Ok(Action::Group(Group::new(
            shared,
            copy_of(parts),
            delays,
            mode,
        )))
    }

    pub(in crate::battle::data::action_rows) fn write_instigator_info(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let to_scratch = bool(f, "UseScratch")?;
        let hitpoints = context_key(&text(f, "HitpointsKey", "")?);
        let shield = context_key(&text(f, "ShieldHitpointsKey", "")?);
        let level = integer_or(f, "HitpointsLevelIndex", -1)?;
        Ok(Action::WriteInstigatorInfoToContext(
            WriteInstigatorInfoToContext::new(shared, to_scratch, hitpoints, shield, level),
        ))
    }

    pub(in crate::battle::data::action_rows) fn blackboard_set_int(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let to_scratch = bool(f, "UseScratch")?;
        let key = action_context::key(&text(f, "Key", "")?);
        let value = self.expression(f.get("Value"))?;
        Ok(Action::BlackboardSetInt(BlackboardSetInt::new(
            shared, to_scratch, key, value,
        )))
    }

    pub(in crate::battle::data::action_rows) fn add_to_context_list(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        // list_contains reads the main board's list first, then the scratch one; only main is modelled.
        if bool(f, "UseScratch")? {
            return Err(Failure::unsupported(format!("{name} lists on the scratch board, not modelled")));
        }
        let key = action_context::key(&text(f, "Key", "")?);
        Ok(Action::AddGameObjectToContextList(AddGameObjectToContextList::new(shared, key)))
    }

    pub(in crate::battle::data::action_rows) fn set_target_from_context(
        &mut self,
        row: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        Ok(Action::SetTargetFromContext(SetTargetFromContext {
            row,
            from_scratch: bool(f, "UseScratch")?,
            key: action_context::key(&text(f, "Key", "")?),
            even_with_combat_component_disabled: bool(f, "EvenWithCombatComponentDisabled")?,
            allow_invalid_target: bool(f, "AllowInvalidTarget")?,
        }))
    }

    pub(in crate::battle::data::action_rows) fn context_to_variable(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let from_scratch = bool(f, "UseScratch")?;
        let key = action_context::key(&text(f, "BlackboardKey", "")?);
        let default_value = integer(f, "DefaultValue")?;
        let variable = match f.get("OutputVariable").filter(|v| !v.is_null()) {
            Some(v) => self.binding.variable_key(&v.as_text())?,
            None => NO_VARIABLE,
        };
        Ok(Action::ContextToVariable(ContextToVariable::new(
            shared,
            from_scratch,
            key,
            default_value,
            variable,
        )))
    }

    pub(in crate::battle::data::action_rows) fn select(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let parts = self.actions(f.get("SubActions"))?;
        // A condition the data writes as a list compiles from its first element.
        let condition = self.expression(first(f.get("Condition")))?;
        let part_conditions = self.expressions(f.get("PerActionConditions"))?.map(copy_of);
        let pass_delay = bool(f, "PassOptionalActionDelay")?;
        Ok(Action::Select(Select::new(
            shared,
            copy_of(parts),
            condition,
            part_conditions,
            pass_delay,
        )))
    }

    pub(in crate::battle::data::action_rows) fn filter(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let condition = self.expression(f.get("Condition"))?;
        let on_true = self.action(f.get("OnTrueAction"))?;
        let on_false = self.action(f.get("OnFalseAction"))?;
        Ok(Action::Filter(Filter::new(
            shared, condition, on_true, on_false,
        )))
    }

    pub(in crate::battle::data::action_rows) fn run_on_instigator(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        Ok(Action::RunOnInstigator(RunOnInstigator::new(
            shared,
            row_name(f.get("ActionToExecute")),
        )))
    }

    pub(in crate::battle::data::action_rows) fn run_action_on_shooter(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        Ok(Action::RunActionOnShooter(RunActionOnShooter::new(
            shared,
            row_name(f.get("ActionToExecute")),
        )))
    }

    pub(in crate::battle::data::action_rows) fn wait_to_activate(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let condition = self.expression(f.get("Condition"))?;
        let on_activate = self.action(f.get("OnActivateAction"))?;
        Ok(Action::WaitToActivate(WaitToActivate::new(
            shared,
            condition,
            on_activate,
        )))
    }

    pub(in crate::battle::data::action_rows) fn with_duration(
        &mut self,
        _name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let duration = integer(f, "ActionDuration")?;
        Ok(Action::WithDuration(WithDuration::new(
            shared,
            duration,
            false,
            Some(IntSupplier::Const(100)),
            false,
        )))
    }

    /// In a battle its run is a run with a duration; its own columns are read only by what the bar
    /// shows.
    pub(in crate::battle::data::action_rows) fn hp_bar_for_duration(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        self.refuse_shared(
            name,
            f,
            &[
                "GameTagsToSet",
                "Singleton",
                "NextAction",
                "ExecuteIfTrue",
                "ActionPausedIfTrue",
            ],
        )?;
        self.with_duration(name, shared, f)
    }
}
