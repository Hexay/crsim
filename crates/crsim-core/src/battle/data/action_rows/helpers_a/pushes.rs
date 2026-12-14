//! ActionRows: uppercut, damagingPushBack (with pushBackDamage and pushBackNoCounter),
//! pushbackFromInstigator and knockback.

use crsim_tables::JNode;

use super::super::build::Build;
use super::super::fields::{bool, bool_or, integer, integer_or, row_name, sets, text};
use super::present_text;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::Action;
use crate::battle::action::{
    damaging_push_back, do_pushback_from_instigator, knockback, mega_knight_uppercut,
};
use crate::battle::data::client_17_456;
use crate::battle::data::damage_type_row::Form;
use crate::battle::data::failure::{Built, Failure};

impl Build<'_> {
    /// An uppercut's columns, each with the loader's default. Refused: a push through the
    /// request's gates and a dash after the delay.
    pub(in super::super) fn uppercut(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        // The start gate and the row's tags are the runtime's.
        self.refuse_unread(name, f, true, true, true)?;
        if !bool_or(f, "IgnorePushbackChecks", false)? {
            return Err(Failure::unsupported(format!(
                "{name} pushes through the pushback request's gates, which is not modelled"
            )));
        }
        if bool_or(f, "DoFollowUpJump", true)? {
            return Err(Failure::unsupported(format!(
                "{name} dashes after its delay, which is not modelled"
            )));
        }
        let push_back_strength = integer(f, "PushBackStrength")?;
        let push_radius_directional_offset = integer_or(f, "PushRadiusDirectionalOffset", 50)?;
        let distance_proportional_push = bool_or(f, "DistanceProportinalPush", false)?;
        let reset_pushback_if_stronger = bool_or(f, "ResetPushbackIfStronger", true)?;
        let dash_follow_up_delay_ms = integer_or(f, "DashFollowUpDelay", 1000)?;
        let reset_avoidance_at_pushback = bool_or(f, "ResetAvoidanceAtPushback", true)?;
        let only_run_action_on_pushback = bool_or(f, "OnlyRunActionOnPushback", true)?;
        let lock_target_after_uppercut = bool_or(f, "LockTargetAfterUppercut", true)?;
        let action_on_targets = self.action(f.get("ActionOnTargets"))?;
        Ok(Action::MegaKnightUppercut(
            mega_knight_uppercut::MegaKnightUppercut::new(
                shared,
                push_back_strength,
                push_radius_directional_offset,
                distance_proportional_push,
                reset_pushback_if_stronger,
                dash_follow_up_delay_ms,
                reset_avoidance_at_pushback,
                only_run_action_on_pushback,
                lock_target_after_uppercut,
                action_on_targets,
            ),
        ))
    }

    /// A carried push's columns. Refused: the shared columns its run does not read, and a row
    /// without either filter; its delay and stop gate are the runtime's.
    pub(in super::super) fn damaging_push_back(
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
                "UpdatePhase",
            ],
        )?;
        for column in ["GameObjectFilter", "PushFilter"] {
            if f.path(column).as_text_or("").is_empty() {
                return Err(Failure::unsupported(format!(
                    "{name} is a carried push without its {column}, which is not modelled"
                )));
            }
        }
        let columns = damaging_push_back::Columns {
            push_back_strength: integer(f, "PushBackStrength")?,
            push_back_radius: integer(f, "PushBackRadius")?,
            continuous_push_back: bool(f, "ContinuosPushBack")?,
            distance_proportional_push: bool(f, "DistanceProportinalPush")?,
            push_back_damage: self.push_back_damage(name, f)?,
            no_counter: self.push_back_no_counter(f)?,
            push_to_side: bool(f, "PushToSide")?,
            push_radius_directional_offset: integer(f, "PushRadiusDirectionalOffset")?,
            game_object_filter: self
                .records()
                .filter(&present_text(f, "GameObjectFilter"))?,
            push_filter: self.records().filter(&present_text(f, "PushFilter"))?,
        };
        Ok(Action::DamagingPushBack(
            damaging_push_back::DamagingPushBack::new(shared, columns),
        ))
    }

    /// A carried push's damage at the first level: a whole number, or the BaseDamage of an inline
    /// damage type. Refused: a type named by row, an inline field other than BaseDamage and Flags,
    /// and a flag other than NoCounter.
    fn push_back_damage(&self, name: &str, f: JNode<'_>) -> Built<i32> {
        let written = self.records().damage_type(f.get("PushBackDamage"))?;
        if let Some(t) = &written
            && t.named()
        {
            return Err(Failure::unsupported(format!(
                "{name} names the damage type row {}, which is not modelled",
                t.name.as_deref().unwrap_or("null")
            )));
        }
        let Some(t) = written.filter(|t| t.form == Form::Inline) else {
            return integer(f, "PushBackDamage");
        };
        for field in &t.fields {
            if field != "BaseDamage" && field != "Flags" {
                return Err(Failure::unsupported(format!(
                    "{name} sets {field} in its PushBackDamage, which is not modelled"
                )));
            }
        }
        for flag in t.flags() {
            if flag != "NoCounter" {
                return Err(Failure::unsupported(format!(
                    "{name} sets the damage flag {flag} on its push, which is not modelled"
                )));
            }
        }
        t.base_damage()
    }

    /// Whether a carried push's inline damage type is flagged NoCounter.
    fn push_back_no_counter(&self, f: JNode<'_>) -> Built<bool> {
        let written = self.records().damage_type(f.get("PushBackDamage"))?;
        Ok(written.is_some_and(|t| t.form == Form::Inline && t.flags().contains("NoCounter")))
    }

    /// A push from its cause's columns, each the loader's default when left out. Refused: no
    /// delay, a mode other than toward the horizontal centre from the cause, the push that skips
    /// the request's checks and a failure action on the owner.
    pub(in super::super) fn pushback_from_instigator(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let delay = integer(f, "PushbackDelay")?;
        let mode = text(f, "DirectionMode", "")?;
        // 17.456 only (census parity): Earthquake_2026_tick_push, libg 0x119e0ac / 0x119e104.
        let immediate = delay <= 0
            && client_17_456::plays(self.records().tables().version())
            && (mode.is_empty() || mode == "FromInstigator");
        if immediate {
            for column in ["SuccessActionOnInstigator", "FailureActionOnInstigator", "SuccessAction"] {
                if row_name(f.get(column)).is_some() {
                    return Err(Failure::unsupported(format!(
                        "{name}, a push from its cause with no PushbackDelay, sets {column}, which is not modelled"
                    )));
                }
            }
        } else if delay <= 0 {
            return Err(Failure::unsupported(format!(
                "{name}, a push from its cause, sets no PushbackDelay, which is not modelled"
            )));
        } else if mode != "ToHorizontalCenterFromInstigator" {
            return Err(Failure::unsupported(format!(
                "{name}, a push from its cause, sets DirectionMode {mode}, which is not modelled"
            )));
        }
        if bool(f, "IgnorePushbackChecks")? {
            return Err(Failure::unsupported(format!(
                "{name}, a push from its cause, sets IgnorePushbackChecks, which is not modelled"
            )));
        }
        if row_name(f.get("FailureAction")).is_some() {
            return Err(Failure::unsupported(format!(
                "{name}, a push from its cause, sets FailureAction, which is not modelled"
            )));
        }
        let columns = do_pushback_from_instigator::Columns {
            delay_ms: delay,
            from_instigator: immediate,
            strength: if f.has_non_null("PushbackStrength") {
                integer(f, "PushbackStrength")?
            } else {
                1000
            },
            directional_offset: if f.has_non_null("PushRadiusDirectionalOffset") {
                integer(f, "PushRadiusDirectionalOffset")?
            } else {
                50
            },
            disallow_tags: self.tags(f, "GameTagsToDisallowPush")?,
            forced: bool_or(f, "ForcedPushback", true)?,
            attack: bool(f, "AttackPushback")?,
            proportional: bool(f, "DistanceProportinalPush")?,
            reset_if_stronger: bool_or(f, "ResetPushbackIfStronger", true)?,
            invisible: bool(f, "PushbackInvisible")?,
            reset_avoidance: bool_or(f, "ResetAvoidanceOnTarget", true)?,
            success_on_instigator: row_name(f.get("SuccessActionOnInstigator")),
            failure_on_instigator: row_name(f.get("FailureActionOnInstigator")),
            success_action: row_name(f.get("SuccessAction")),
        };
        Ok(Action::DoPushbackFromInstigator(
            do_pushback_from_instigator::DoPushbackFromInstigator::new(shared, columns),
        ))
    }

    /// A knock's columns; a row with the no-collision tag is refused.
    pub(in super::super) fn knockback(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        // 17.456 only (census parity): Firecracker_crazy_3's knock tags NO_MOVE (craft MEC).
        let tagged = client_17_456::plays(self.records().tables().version());
        self.refuse_unread(name, f, true, false, tagged)?;
        if sets(f, "ApplyNoCollisionTag") {
            return Err(Failure::unsupported(format!(
                "{name}, a knock, sets ApplyNoCollisionTag, which is not modelled"
            )));
        }
        // Built as it is scheduled, for the unit that lands.
        let landing = row_name(f.get("ActionOnLanding"));
        let height = integer(f, "Height")?;
        let duration_ms = integer(f, "Duration")?;
        let pass_instigator = bool_or(f, "PassInstigatorToLandingAction", false)?;
        Ok(Action::Knockback(knockback::Knockback::new(
            shared,
            height,
            duration_ms,
            landing,
            pass_instigator,
        )))
    }
}
