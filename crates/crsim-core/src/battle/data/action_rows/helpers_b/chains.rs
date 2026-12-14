//! Build.attackChain and dashingAttackChain.

use crsim_tables::JNode;

use super::resolvers::ResolverParts;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::attack_chain::{AttackChain, AttackChainColumns};
use crate::battle::action::battle_action::Action;
use crate::battle::action::dashing_attack_chain::{DashingAttackChain, DashingAttackChainColumns};
use crate::battle::action::run_on_resolved_objects::check_strategy;
use crate::battle::data::action_rows::build::Build;
use crate::battle::data::action_rows::fields::{bool, bool_or, integer_or, row_name, text};
use crate::battle::data::failure::{Built, Failure};

impl Build<'_> {
    /// The parts of a chain's one-strategy resolver; `verb` is "chains" or "dashes".
    fn chain_parts(&self, name: &str, verb: &str, f: JNode<'_>) -> Built<(String, ResolverParts)> {
        let resolver_name = text(f, "TargetResolver", "")?;
        if resolver_name.is_empty() {
            return Err(Failure::unsupported(format!(
                "{name} {verb} with no target resolver, which is not modelled"
            )));
        }
        let parts = self.resolver_parts(name, &resolver_name)?;
        if parts.strategies.len() != 1 {
            return Err(Failure::unsupported(format!(
                "{name} {verb} through {resolver_name}, of more than one strategy, whose ranking is not modelled"
            )));
        }
        for strategy in &parts.strategies {
            check_strategy(strategy, name, &resolver_name)?;
        }
        Ok((resolver_name, parts))
    }

    pub(in super::super) fn attack_chain(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        self.refuse_shared(
            name,
            f,
            &[
                "NextAction",
                "NextActionWait",
                "ForceStopIfTrue",
                "ActionPausedIfTrue",
                "Singleton",
                "PerformAttackOnReach",
                "ForgetRangeAlwaysOn",
                "ForgetAllTargetsIfNoNewOnes",
                "ForgetOldestTargetIfNoNewOnes",
                "OnNoTargetFound",
            ],
        )?;
        if integer_or(f, "ReachRange", -1)? >= 0 || integer_or(f, "ForgetTargetRange", 0)? != 0 {
            return Err(Failure::unsupported(format!(
                "{name} sets a reach or forget range on an ActionAttackChain, not modelled"
            )));
        }
        if bool_or(f, "CanUseDefaultTargetAsFallback", true)? {
            return Err(Failure::unsupported(format!(
                "{name} falls back on the default target, which is not modelled"
            )));
        }
        let (resolver, parts) = self.chain_parts(name, "chains", f)?;
        let buff = text(f, "ChainPhaseBuff", "")?;
        if !buff.is_empty() {
            self.records().buff(&buff)?;
        }
        let columns = AttackChainColumns {
            resolver,
            filter: parts.filter,
            cone: parts.cone,
            strategies: parts.strategies,
            chain_count: integer_or(f, "ChainCount", 0)?,
            reset_target_after_reach: bool_or(f, "ResetTargetAfterReach", true)?,
            on_chain_began: row_name(f.get("OnChainBegan")),
            on_reach_target: row_name(f.get("OnReachTarget")),
            on_target_died: row_name(f.get("OnTargetDied")),
            on_chain_complete: row_name(f.get("OnChainComplete")),
            on_finished_action: row_name(f.get("OnFinishedAction")),
            chain_phase_buff: (!buff.is_empty()).then_some(buff),
            max_duration_ms: integer_or(f, "MaxDurationMs", 10000)?,
            chain_complete_if: self.expression(f.get("ChainCompleteIfTrue"))?,
            pause_if_attack_speed_zero: bool(f, "PauseIfAttackSpeedZero")?,
            stop_movement_when_at_target: bool(f, "StopMovementWhenAtTarget")?,
        };
        Ok(Action::AttackChain(AttackChain::new(shared, columns)))
    }

    pub(in super::super) fn dashing_attack_chain(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        self.refuse_shared(
            name,
            f,
            &[
                "NextAction",
                "NextActionWait",
                "ForceStopIfTrue",
                "ActionPausedIfTrue",
                "Singleton",
                "OnDashChainBegan",
                "OnDashReachTarget",
                "OnTargetDied",
                "OnChainComplete",
                "OnNoTargetFound",
            ],
        )?;
        let dash_count = integer_or(f, "DashCount", 0)?;
        if dash_count != 1 {
            return Err(Failure::unsupported(format!(
                "{name} dashes {dash_count} times, whose chain no reference holds"
            )));
        }
        if !bool_or(f, "ResetTargetAfterDash", true)? {
            return Err(Failure::unsupported(format!(
                "{name} keeps its target after the dash, which no reference holds"
            )));
        }
        let (resolver, parts) = self.chain_parts(name, "dashes", f)?;
        let columns = DashingAttackChainColumns {
            resolver,
            filter: parts.filter,
            cone: parts.cone,
            strategies: parts.strategies,
            dash_count,
        };
        Ok(Action::DashingAttackChain(DashingAttackChain::new(
            shared, columns,
        )))
    }
}
