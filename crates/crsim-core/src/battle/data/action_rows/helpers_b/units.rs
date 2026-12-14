//! Build.setCharacterLevel, laserBall, spawnGuard, ghostEvo, ghostSummon and refuseGhostShared.

use crsim_tables::JNode;

use super::listed;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::Action;
use crate::battle::action::ghost_evo::{GhostEvo, GhostEvoColumns, GhostEvoSummon};
use crate::battle::action::laser_ball::{LaserBall, LaserBallColumns};
use crate::battle::action::set_character_level::SetCharacterLevel;
use crate::battle::action::spawn_guard::{SpawnGuard, SpawnGuardColumns};
use crate::battle::data::action_rows::build::Build;
use crate::battle::data::action_rows::fields::{
    bool, bool_or, integer, integer_or, ints, row_name, sets, text,
};
use crate::battle::data::failure::{Built, Failure};

fn refused(message: String) -> Failure {
    Failure::unsupported(message)
}

impl Build<'_> {
    pub(in super::super) fn set_character_level(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let on_parent = bool(f, "ExecuteOnParent")?;
        if !f.has_non_null("RelativeLevelAdjustmentExpression") {
            let relative = integer(f, "RelativeLevelAdjustment")?;
            let absolute = integer_or(f, "AbsoluteLevelToSet", 1)?;
            return Ok(Action::SetCharacterLevel(SetCharacterLevel::new(
                shared, relative, absolute, on_parent,
            )));
        }
        if f.has("RelativeLevelAdjustment") || f.has("AbsoluteLevelToSet") {
            return Err(refused(format!(
                "{name} writes its level as an expression and as a number, which no data version writes together"
            )));
        }
        let Some(adjustment) = self.expression(f.get("RelativeLevelAdjustmentExpression"))? else {
            return Err(refused(format!(
                "{name} writes an empty level expression, which is not modelled"
            )));
        };
        Ok(Action::SetCharacterLevel(SetCharacterLevel::of_expression(
            shared, adjustment, on_parent,
        )))
    }

    pub(in super::super) fn laser_ball(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        for column in [
            "PermanentDetection",
            "ResetDetetcedUnitsAfterHit",
            "DetectionCooldownAfterHit",
            "OnAttackActionList",
            "Singleton",
            "NextAction",
            "GameTagsToSet",
        ] {
            if sets(f, column) {
                return Err(refused(format!(
                    "{name} is a laser ball that sets {column}, which is not modelled"
                )));
            }
        }
        if text(f, "HitFilter", "")?.is_empty() {
            return Err(refused(format!(
                "{name} is a laser ball without a filter, which is not modelled"
            )));
        }
        let detection_radius = integer(f, "DetectionRadius")?;
        let first_hit_delay_ms = integer(f, "FirstHitDelay")?;
        let hit_frequency_ms = integer(f, "HitFrequency")?;
        let hit_filter = self.records().filter(&f.path("HitFilter").as_text())?;
        let max_unit_per_action_list = ints(f, "MaxUnitPerActionList")?;
        let on_detected = self.actions(f.get("OnDetectedUnitActionList"))?;
        let columns = LaserBallColumns::new(
            detection_radius,
            first_hit_delay_ms,
            hit_frequency_ms,
            hit_filter,
            max_unit_per_action_list,
            on_detected,
        );
        Ok(Action::LaserBall(LaserBall::new(shared, columns)))
    }

    pub(in super::super) fn spawn_guard(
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
                "ForceStopIfTrue",
                "UpdatePhase",
            ],
        )?;
        // The guard must read as a unit here, so a row the battle cannot take is refused as the
        // action is built rather than when it runs.
        let guard = text(f, "SpawnData", "")?;
        self.records().unit(&guard)?;
        let area_effect = text(f, "SpawnAEO", "")?;
        if !area_effect.is_empty() {
            let unmodelled = &self.records().area_effect(&area_effect)?.unmodelled_columns;
            if !unmodelled.is_empty() {
                return Err(refused(format!(
                    "{name} makes {area_effect}, which sets columns not modelled: {}",
                    listed(unmodelled)
                )));
            }
        }
        let appear_behind_at_distance = integer(f, "AppearBehindAtDistance")?;
        let target_radius = if f.has_non_null("TargetRadius") {
            f.path("TargetRadius").as_int()
        } else {
            1000
        };
        let guard_tags = self
            .rows
            .tag_mask("NO_CHECKCOLLISIONS,NO_CHECKAVOIDANCE,NO_BUFFS")?;
        let shadow_tag = self.rows.tag_mask("NO_SHADOW")?;
        let columns = SpawnGuardColumns {
            spawn_data: guard,
            appear_behind_at_distance,
            target_radius,
            spawn_aeo: (!area_effect.is_empty()).then_some(area_effect),
            guard_tags,
            shadow_tag,
        };
        Ok(Action::SpawnGuard(SpawnGuard::new(shared, columns)))
    }

    pub(in super::super) fn ghost_evo(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        self.refuse_ghost_shared(name, f)?;
        let summon = self.action(f.get("SummonActionData"))?;
        let Some(summon) = summon.filter(|id| matches!(self.get(*id), Action::GhostEvoSummon(_)))
        else {
            return Err(refused(format!(
                "{name} names a summon row of another class, which is not modelled"
            )));
        };
        // The summon delay is read from this row and handed to the summon runs it makes.
        let delay = integer(f, "SummonSpawnDelay")?;
        let Action::GhostEvoSummon(summon_row) = self.get(summon) else {
            unreachable!("checked above")
        };
        let with_delay = summon_row.with_delay(delay);
        // with_delay makes a new action: a distinct node, not the memoized row.
        let summon = self.push(Action::GhostEvoSummon(with_delay));
        let columns = GhostEvoColumns {
            // The loader's default distance is 250.
            summon_distance: integer_or(f, "SummonDistance", 250)?,
            damage_area: row_name(f.get("DamageAEO")),
            damage_area_delay_ms: integer(f, "DamageAEOSpawnDelay")?,
            left_area: row_name(f.get("LeftSummonAreaType")),
            right_area: row_name(f.get("RightSummonAreaType")),
            summon,
        };
        Ok(Action::GhostEvo(GhostEvo::new(shared, columns)))
    }

    pub(in super::super) fn ghost_summon(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        self.refuse_ghost_shared(name, f)?;
        if bool(f, "InstantHitForSummons")?
            || f.has_non_null("ActionOnSummons")
            || !bool_or(f, "UseDeployForSummons", true)?
        {
            return Err(refused(format!(
                "{name} hits at once, runs an action on its summons or spawns them without their deploy, which is not modelled"
            )));
        }
        Ok(Action::GhostEvoSummon(GhostEvoSummon::new(
            shared,
            row_name(f.get("LeftSummonType")),
            row_name(f.get("RightSummonType")),
            0,
        )))
    }

    fn refuse_ghost_shared(&self, name: &str, f: JNode<'_>) -> Built<()> {
        self.refuse_shared(
            name,
            f,
            &[
                "GameTagsToSet",
                "Singleton",
                "NextAction",
                "ExecuteIfTrue",
                "ActionPausedIfTrue",
                "ForceStopIfTrue",
                "AffectedByHitSpeed",
                "UpdatePhase",
                "ActionDelay",
            ],
        )
    }
}
