//! ActionRows: the inline cases of the switch from ActionRunOnAttached on.
//! Split: this file holds ActionRunOnAttached through ActionCreateParallelProjectiles;
//! `switch_cases_more/units.rs` holds ActionClone on.

mod units;

use crsim_tables::JNode;

use super::build::Build;
use super::fields::{bool, integer, row_name, sets, text};
use crate::battle::action::ability_delivered::AbilityDelivered;
use crate::battle::action::use_ability::UseAbility;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::Action;
use crate::battle::action::change_game_object_data::ChangeGameObjectData;
use crate::battle::action::create_parallel_projectiles::CreateParallelProjectiles;
use crate::battle::action::filter_by_enemy::FilterByEnemy;
use crate::battle::action::hide::Hide;
use crate::battle::action::mirrored_extra_spell::MirroredExtraSpell;
use crate::battle::action::projectile_deflected::ProjectileDeflected;
use crate::battle::action::reset_path::ResetPath;
use crate::battle::action::reset_target::ResetTarget;
use crate::battle::action::run_action_on_instigator_death::RunActionOnInstigatorDeath;
use crate::battle::action::run_action_on_troop_destroyed::RunActionOnTroopDestroyed;
use crate::battle::action::run_if_game_object_exists::RunIfGameObjectExists;
use crate::battle::action::run_if_instigator_matches::RunIfInstigatorMatches;
use crate::battle::action::run_on_attached::RunOnAttached;
use crate::battle::action::soul_drain::SoulDrain;
use crate::battle::data::failure::{Built, Failure};

impl Build<'_> {
    pub(super) fn run_on_attached(&mut self, _name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        Ok(Action::RunOnAttached(RunOnAttached::new(
            shared,
            row_name(f.get("ActionToRun")),
        )))
    }

    pub(super) fn reset_path(&mut self, _name: &str, shared: ActionRow, _f: JNode<'_>) -> Built<Action> {
        Ok(Action::ResetPath(ResetPath::new(shared)))
    }

    pub(super) fn reset_target(&mut self, _name: &str, shared: ActionRow, _f: JNode<'_>) -> Built<Action> {
        Ok(Action::ResetTarget(ResetTarget::new(shared)))
    }

    pub(super) fn ability_delivered(&mut self, _name: &str, shared: ActionRow, _f: JNode<'_>) -> Built<Action> {
        Ok(Action::AbilityDelivered(AbilityDelivered::new(shared)))
    }

    pub(super) fn use_ability(&mut self, _name: &str, shared: ActionRow, _f: JNode<'_>) -> Built<Action> {
        Ok(Action::UseAbility(UseAbility::new(shared)))
    }

    pub(super) fn projectile_deflected(&mut self, _name: &str, shared: ActionRow, _f: JNode<'_>) -> Built<Action> {
        Ok(Action::ProjectileDeflected(ProjectileDeflected::new(shared)))
    }

    pub(super) fn filter_by_enemy(&mut self, name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        self.refuse_unread(name, f, true, false, false)?;
        let same_team = self.action(f.get("IsSameTeamAction"))?;
        let enemy = self.action(f.get("IsEnemyAction"))?;
        Ok(Action::FilterByEnemy(FilterByEnemy::new(shared, same_team, enemy)))
    }

    pub(super) fn change_game_object_data(&mut self, name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        if f.has_non_null("NewProjectileData") {
            if f.has_non_null("NewCharacterData") || bool(f, "ResetTarget")? {
                return Err(Failure::unsupported(format!(
                    "{name} swaps a projectile's row and sets a character's, not modelled"
                )));
            }
            let projectile = f.path("NewProjectileData").as_text();
            let unmodelled = &self.records().projectile(&projectile)?.unmodelled_columns;
            if !unmodelled.is_empty() {
                return Err(Failure::unsupported(format!(
                    "{name} swaps to {projectile}, which sets columns not modelled: [{}]",
                    unmodelled.join(", ")
                )));
            }
            return Ok(Action::ChangeGameObjectData(ChangeGameObjectData::with_projectile(
                shared,
                None,
                false,
                Some(projectile),
            )));
        }
        let new_row = text(f, "NewCharacterData", "")?;
        self.records().unit(&new_row)?;
        let reset_target = bool(f, "ResetTarget")?;
        Ok(Action::ChangeGameObjectData(ChangeGameObjectData::new(
            shared,
            new_row,
            reset_target,
        )))
    }

    pub(super) fn hide(&mut self, name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        self.refuse_shared(
            name,
            f,
            &[
                "NextActionWait",
                "ExecuteIfTrue",
                "ActionPausedIfTrue",
                "ActionDelay",
                "UpdatePhase",
            ],
        )?;
        let duration = integer(f, "Duration")?;
        // The loader stores true for an empty column.
        let stop_when_hider_dies =
            !f.has_non_null("StopWhenHiderDies") || bool(f, "StopWhenHiderDies")?;
        let hidden = self.rows.tag_mask("HIDDEN")?;
        Ok(Action::Hide(Hide::new(shared, duration, stop_when_hider_dies, hidden)))
    }

    pub(super) fn run_action_on_instigator_death(&mut self, name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        self.refuse_unread(name, f, true, false, false)?;
        let Some(to_run) = self.action(f.get("ActionToRun"))? else {
            return Err(Failure::unsupported(format!(
                "{name} waits for its cause with no action to run, not modelled"
            )));
        };
        Ok(Action::RunActionOnInstigatorDeath(RunActionOnInstigatorDeath::new(shared, to_run)))
    }

    pub(super) fn run_action_on_troop_destroyed(&mut self, name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        self.refuse_unread(name, f, true, false, false)?;
        for column in ["MaxTriggerCount", "MaxRange", "MatchName"] {
            if sets(f, column) {
                return Err(Failure::unsupported(format!(
                    "{name} sets {column}, a column of a destroyed-object listener not modelled"
                )));
            }
        }
        let troop_filter = text(f, "TroopFilter", "")?;
        let to_run = self.action(f.get("ActionToRun"))?;
        let filter = if troop_filter.is_empty() {
            None
        } else {
            Some(self.records().filter(&troop_filter)?)
        };
        let own_spawned = bool(f, "MatchOnlyOwnSpawnedTroops")?;
        // The loader stores true for an empty column.
        let same_owner_index = !f.has_non_null("MatchOnlyFromSameOwnerIndex")
            || bool(f, "MatchOnlyFromSameOwnerIndex")?;
        Ok(Action::RunActionOnTroopDestroyed(RunActionOnTroopDestroyed::new(
            shared,
            to_run,
            filter,
            own_spawned,
            same_owner_index,
        )))
    }

    pub(super) fn soul_drain(&mut self, name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        // The start gate is the runtime's: asked as the flight starts.
        self.refuse_unread(name, f, true, true, false)?;
        let flight = integer(f, "ConstantFlightDuration")?;
        let on_reached = self.action(f.get("ActionOnTargetReached"))?;
        Ok(Action::SoulDrain(SoulDrain::new(shared, flight, on_reached)))
    }

    pub(super) fn run_if_game_object_exists(&mut self, _name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        let filter = if f.has_non_null("GameObjectFilter") {
            Some(self.records().filter(&f.path("GameObjectFilter").as_text())?)
        } else {
            None
        };
        let match_ids = self.global_ids(f.get("MatchName"))?;
        let exclude_ids = self.global_ids(f.get("ExcludeName"))?;
        let needed = if f.has("NumMatchesNeeded") {
            f.path("NumMatchesNeeded").as_int()
        } else {
            1
        };
        let on_match = self.action(f.get("ActionToRun"))?;
        let on_no_match = self.action(f.get("ActionToRunIfNoMatch"))?;
        Ok(Action::RunIfGameObjectExists(RunIfGameObjectExists::new(
            shared,
            filter,
            match_ids,
            exclude_ids,
            needed,
            on_match,
            on_no_match,
        )))
    }

    pub(super) fn run_if_instigator_matches(&mut self, _name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        let filter = if f.has_non_null("GameObjectFilter") {
            Some(self.records().filter(&f.path("GameObjectFilter").as_text())?)
        } else {
            None
        };
        let match_ids = self.global_ids(f.get("MatchName"))?;
        let on_match = self.action(f.get("ActionToRun"))?;
        let on_no_match = self.action(f.get("ActionToRunIfNoMatch"))?;
        Ok(Action::RunIfInstigatorMatches(RunIfInstigatorMatches::new(
            shared,
            filter,
            match_ids,
            on_match,
            on_no_match,
        )))
    }

    pub(super) fn mirrored_extra_spell(&mut self, _name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        Ok(Action::MirroredExtraSpell(MirroredExtraSpell::new(
            shared,
            text(f, "Projectile", "")?,
        )))
    }

    pub(super) fn create_parallel_projectiles(&mut self, _name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        let projectile = text(f, "ProjectileType", "")?;
        let count = integer(f, "ProjectileCount")?;
        let distance = integer(f, "ProjectileDistance")?;
        Ok(Action::CreateParallelProjectiles(CreateParallelProjectiles::new(
            shared,
            (!projectile.is_empty()).then_some(projectile),
            count,
            distance,
        )))
    }
}
