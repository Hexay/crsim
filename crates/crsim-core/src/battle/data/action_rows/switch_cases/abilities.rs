//! The switch's cases ActionActivateOnCardDeploy through ActionGoblinsteinAbility.

use crsim_tables::JNode;

use super::super::build::Build;
use super::super::fields::{bool, bool_or, integer, ints, row_name, text};
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::Action;
use crate::battle::action::card_deploy_listener::CardDeployListener;
use crate::battle::action::champion_ability::ChampionAbility;
use crate::battle::action::functions::IntUnaryOperator;
use crate::battle::action::goblinstein_ability::{GoblinsteinAbility, GoblinsteinAbilityColumns};
use crate::battle::action::override_ability_button_state::{
    OverrideAbilityButtonState, state_named,
};
use crate::battle::action::ready_champion_ability::ReadyChampionAbility;
use crate::battle::action::run_if_unit_group_contains::RunIfUnitGroupContains;
use crate::battle::action::run_on_card_deploy::{ENEMY_ONLY, RunOnCardDeploy};
use crate::battle::action::run_on_matching_units_in_group::RunOnMatchingUnitsInGroup;
use crate::battle::action::timer_quest::TimerQuest;
use crate::battle::data::client_17_456;
use crate::battle::data::failure::{Built, Failure};

/// The shared columns the ability rows below refuse; ForceStopIfTrue last (see `run_on_card_deploy`).
const ABILITY_UNREAD: [&str; 6] = [
    "GameTagsToSet",
    "Singleton",
    "NextAction",
    "ExecuteIfTrue",
    "ActionPausedIfTrue",
    "ForceStopIfTrue",
];

impl Build<'_> {
    pub(in crate::battle::data::action_rows) fn card_deploy_listener(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        self.refuse_shared(name, f, &ABILITY_UNREAD)?;
        let group = text(f, "CardGroup", "")?;
        let cards = if group.is_empty() {
            None
        } else {
            Some(self.records().card_group(&group)?)
        };
        let heroes = if group.is_empty() {
            None
        } else {
            Some(self.records().card_group_heroes(&group)?)
        };
        let evaluate_deployed = bool(f, "EvaluateDeployedCard")?;
        let elixir_cost = integer(f, "ElixirCost")?;
        let on_activate = row_name(f.get("OnActivateAction"));
        Ok(Action::CardDeployListener(CardDeployListener::new(
            shared,
            group,
            cards,
            heroes,
            evaluate_deployed,
            elixir_cost,
            on_activate,
        )))
    }

    /// Client 17.456. Its ForceStopIfTrue is the run pass's; the other shared columns refuse.
    pub(in crate::battle::data::action_rows) fn run_on_card_deploy(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        self.refuse_shared(name, f, &ABILITY_UNREAD[..5])?;
        let owners = text(f, "AcceptedOwners", "")?;
        if owners != ENEMY_ONLY {
            return Err(Failure::unsupported(format!(
                "{name} runs on cards its AcceptedOwners {owners:?} play, which is not modelled"
            )));
        }
        let action = row_name(f.get("ActionToRunOnAcceptedCard"))
            .ok_or_else(|| Failure::unsupported(format!("{name} names no ActionToRunOnAcceptedCard")))?;
        Ok(Action::RunOnCardDeploy(RunOnCardDeploy::new(shared, action)))
    }

    pub(in crate::battle::data::action_rows) fn champion_ability(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        self.refuse_shared(name, f, &ABILITY_UNREAD)?;
        let allow = !f.has_non_null("AllowDynamicReassignments")
            || f.path("AllowDynamicReassignments").as_boolean();
        Ok(Action::ChampionAbility(ChampionAbility::new(shared, allow)))
    }

    pub(in crate::battle::data::action_rows) fn override_ability_button_state(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let Some(champion) = row_name(f.get("ChampionCharacterData")) else {
            return Err(Failure::unsupported(format!(
                "{name} names no champion, which is not modelled"
            )));
        };
        let state = text(f, "StateToSet", "")?;
        let state = if state.is_empty() {
            0
        } else {
            state_named(&state)
        };
        let reset_charges = bool(f, "ResetCharges")?;
        let persistent = bool_or(f, "Persistent", true)?;
        Ok(Action::OverrideAbilityButtonState(
            OverrideAbilityButtonState::new(shared, champion, state, reset_charges, persistent),
        ))
    }

    pub(in crate::battle::data::action_rows) fn ready_champion_ability(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        // ReadyAbility is on unless the row turns it off.
        if bool_or(f, "ReadyAbility", true)? {
            return Err(Failure::unsupported(format!(
                "{name} sets ReadyAbility, which is not modelled"
            )));
        }
        if bool(f, "RecoverCharge")? {
            return Err(Failure::unsupported(format!(
                "{name} sets RecoverCharge, which is not modelled"
            )));
        }
        Ok(Action::ReadyChampionAbility(ReadyChampionAbility::new(
            shared,
            bool(f, "ForceCooldown")?,
        )))
    }

    pub(in crate::battle::data::action_rows) fn run_if_unit_group_contains(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let filter = self.object_filter(name, f)?;
        let on_match = self.action(f.get("Action"))?;
        let on_no_match = self.action(f.get("ActionIfNoMatch"))?;
        Ok(Action::RunIfUnitGroupContains(RunIfUnitGroupContains::new(
            shared,
            filter,
            on_match,
            on_no_match,
        )))
    }

    pub(in crate::battle::data::action_rows) fn run_on_matching_units_in_group(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        // Built here so that what it runs is checked with the tree; each run builds it afresh for
        // the object it runs on.
        let client_17_456 = client_17_456::plays(self.records().tables().version());
        if !client_17_456 && f.get("MaxRange").is_some() {
            return Err(Failure::unsupported(format!("{name} sets MaxRange, which is not modelled")));
        }
        self.action(f.get("ActionToRun"))?;
        // 17.456: MaxRange 0 reaches every member (craft MFE: both AngryBarbarians_crazy_2, 1000 apart).
        let max_range = integer(f, "MaxRange")?;
        if max_range != 0 {
            return Err(Failure::unsupported(format!(
                "{name} sets MaxRange {max_range}, a range on a group run not modelled"
            )));
        }
        let filter = self.object_filter(name, f)?;
        Ok(Action::RunOnMatchingUnitsInGroup(
            RunOnMatchingUnitsInGroup::new(
                shared,
                filter,
                row_name(f.get("ActionToRun")),
                client_17_456,
            ),
        ))
    }

    /// Also ActionMiniPekkaHeroQuest: the hero Mini Pekka's quest builds the timer's own run.
    pub(in crate::battle::data::action_rows) fn timer_quest(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let bar_type = text(f, "Type", "Continuous")?;
        if bar_type != "Continuous" {
            return Err(Failure::unsupported(format!(
                "{name} sets Type {bar_type}, a segmented bar, which is not modelled"
            )));
        }
        if f.has_non_null("OnMaxResetsReachedAction") {
            return Err(Failure::unsupported(format!(
                "{name} sets OnMaxResetsReachedAction, the action after its last interval, which is not modelled"
            )));
        }
        // The game's loader takes a row without the column as one that follows the hit speed.
        let affected = bool_or(f, "AffectedByHitSpeed", true)?;
        let intervals = ints(f, "Intervals")?;
        let start_at = integer(f, "IntervalStartAt")?;
        let start_delay = integer(f, "StartTimerDelay")?;
        let max_resets = integer(f, "MaxResets")?;
        let upgrade_if = self.expression(f.get("UpgradeBarIfTrue"))?;
        let upgrade_amounts = ints(f, "AmountToIncreaseOnUpgradeBarList")?;
        let on_interval = self.action(f.get("OnIntervalReachedAction"))?;
        let hit_speed = if affected {
            self.binding.hit_speed()
        } else {
            IntUnaryOperator::Identity
        };
        let quest = TimerQuest::new(
            shared,
            intervals,
            start_at,
            start_delay,
            max_resets,
            upgrade_if,
            upgrade_amounts,
            on_interval,
            hit_speed,
        )?;
        Ok(Action::TimerQuest(quest))
    }

    pub(in crate::battle::data::action_rows) fn goblinstein_ability(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let mut unread = ABILITY_UNREAD.to_vec();
        unread.push("AffectedByHitSpeed");
        self.refuse_shared(name, f, &unread)?;
        let targets = row_name(f.get("TetherDamageTargets"));
        let tether_duration_ms = integer(f, "TetherDuration")?;
        let death_area_effect = row_name(f.get("DeathAreaEffectData"));
        let tether_width = integer(f, "TetherWidth")?;
        let tether_damage = integer(f, "TetherDamage")?;
        let tether_crown_tower_damage = integer(f, "TetherCrownTowerDamage")?;
        let tether_hit_interval_ms = integer(f, "TetherHitInterval")?;
        let tether_hit_action_interval_ms = integer(f, "TetherHitActionInterval")?;
        let tether_damage_targets = match targets {
            Some(t) => Some(self.records().filter(&t)?),
            None => None,
        };
        let columns = GoblinsteinAbilityColumns {
            tether_duration_ms,
            death_area_effect,
            tether_width,
            tether_damage,
            tether_crown_tower_damage,
            tether_hit_interval_ms,
            tether_hit_action_interval_ms,
            tether_damage_targets,
            tether_hit_action: row_name(f.get("TetherHitAction")),
            on_tether_activation_action: row_name(f.get("OnTetherActivationAction")),
            on_tether_activation_action_on_connected_unit: row_name(
                f.get("OnTetherActivationActionOnConnectedUnit"),
            ),
        };
        Ok(Action::GoblinsteinAbility(GoblinsteinAbility::new(
            shared, columns,
        )))
    }
}
