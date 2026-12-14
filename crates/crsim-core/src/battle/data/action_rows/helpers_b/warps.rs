//! Build.bossBanditAbility and warpCharacter.

use crsim_tables::JNode;

use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::Action;
use crate::battle::action::boss_bandit_ability::{BossBanditAbility, BossBanditAbilityColumns};
use crate::battle::action::warp_character::{
    AbsolutePoint, WarpCharacter, WarpCharacterColumns, WarpCharacterFlight,
};
use crate::battle::data::action_rows::build::Build;
use crate::battle::data::client_17_456;
use crate::battle::data::action_rows::fields::{
    bool, bool_or, integer, integer_or, row_name, text,
};
use crate::battle::data::failure::{Built, Failure};

fn refused(message: String) -> Failure {
    Failure::unsupported(message)
}

impl Build<'_> {
    pub(in super::super) fn boss_bandit_ability(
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
            ],
        )?;
        if !bool(f, "AllowWarpWhenMovementSpeedZero")? || !bool(f, "AllowWarpWhenAttackSpeedZero")?
        {
            return Err(refused(format!(
                "{name} asks its unit's speeds before it warps, which is not modelled"
            )));
        }
        let Some(warp) = self.action(f.get("WarpAction"))? else {
            return Err(refused(format!(
                "{name} has no warp row, which is not modelled"
            )));
        };
        if integer(f, "ReleaseLockDelay")? < 1 {
            return Err(refused(format!(
                "{name} releases its lock in the warp's own step, which is not modelled"
            )));
        }
        let columns = BossBanditAbilityColumns {
            warp_delay_ms: integer(f, "WarpDelay")?,
            lock_delay_ms: integer(f, "LockDelay")?,
            release_lock_delay_ms: integer(f, "ReleaseLockDelay")?,
            warp_action: warp,
            // The loader defaults the dash wait to on.
            wait_for_dash_to_finish: bool_or(f, "WaitForDashToFinish", true)?,
        };
        Ok(Action::BossBanditAbility(BossBanditAbility::new(
            shared, columns,
        )))
    }

    pub(in super::super) fn warp_character(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        // A relative warp's start gate is the runtime's, asked as the warp starts.
        self.refuse_shared(
            name,
            f,
            &[
                "GameTagsToSet",
                "NextActionWait",
                "ActionPausedIfTrue",
                "ForceStopIfTrue",
                "MakeUntargetableForTickAfterWarp",
            ],
        )?;
        let mode = text(f, "WarpMode", "")?;
        let injected = mode == "InjectedCharacter";
        if client_17_456::plays(self.records().tables().version()) {
            if mode == "AbsoluteWarp" {
                return self.absolute_warp(name, shared, f);
            }
        } else if f.has_non_null("XWarpExpression") {
            // Census parity: 16.635.8 keeps the unread-column refusal.
            return Err(refused(format!("{name} sets XWarpExpression, which is not modelled")));
        }
        if !mode.is_empty() && mode != "RelativeWarp" && !injected {
            return Err(refused(format!(
                "{name} warps in mode {mode}, which is not modelled"
            )));
        }
        let speed = integer(f, "Speed")?;
        let mut flight = None;
        if injected {
            self.refuse_shared(name, f, &["NextAction", "ExecuteIfTrue"])?;
            if speed <= 0 {
                return Err(refused(format!(
                    "{name} warps to an injected target with no Speed, which is not modelled"
                )));
            }
            if integer(f, "OffsetToTargetConsideringDirectionToTower")? != 0 {
                return Err(refused(format!(
                    "{name} sets OffsetToTargetConsideringDirectionToTower, whose tower pick is not modelled"
                )));
            }
            flight = Some(WarpCharacterFlight {
                speed_per_step: speed,
                acceleration: integer_or(f, "Acceleration", 1000)?,
                offset_x: integer(f, "OffsetX")?,
                offset_y: integer(f, "OffsetY")?,
                force_keep_target: bool(f, "ForceKeepTargetAfterWarp")?,
                on_warp_end: row_name(f.get("OnWarpEndAction")),
            });
        } else {
            self.refuse_shared(
                name,
                f,
                &[
                    "Singleton",
                    "Acceleration",
                    "OnWarpEndAction",
                    "ForceKeepTargetAfterWarp",
                    "TargetResolver",
                ],
            )?;
            // A relative warp with a speed flies toward a point near the map's origin.
            for column in [
                "Speed",
                "OffsetX",
                "OffsetY",
                "OffsetToTargetConsideringDirectionToTower",
            ] {
                if integer(f, column)? != 0 {
                    return Err(refused(format!(
                        "{name} sets {column} on a relative warp, not modelled"
                    )));
                }
            }
        }
        Ok(Action::WarpCharacter(WarpCharacter::new(
            shared,
            warp_columns(f)?,
            flight,
        )))
    }

    /// 17.456 AbsoluteWarp (libg run start 0x12eaf2c): X then Y expression, else WarpX/WarpY, plus offsets.
    fn absolute_warp(&mut self, name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        self.refuse_shared(
            name,
            f,
            &[
                "GameTagsToSet",
                "NextAction",
                "NextActionWait",
                "ExecuteIfTrue",
                "ActionPausedIfTrue",
                "ForceStopIfTrue",
                "MakeUntargetableForTickAfterWarp",
                "OnWarpEndAction",
                "ForceKeepTargetAfterWarp",
                "TargetResolver",
            ],
        )?;
        let speed = integer(f, "Speed")?;
        if speed <= 0 || integer(f, "OffsetToTargetConsideringDirectionToTower")? != 0 {
            return Err(refused(format!(
                "{name} is an absolute warp with no Speed or a tower offset, not modelled"
            )));
        }
        let flight = WarpCharacterFlight {
            speed_per_step: speed,
            acceleration: integer_or(f, "Acceleration", 1000)?,
            offset_x: integer(f, "OffsetX")?,
            offset_y: integer(f, "OffsetY")?,
            force_keep_target: false,
            on_warp_end: None,
        };
        let point = AbsolutePoint {
            x: self.expression(f.get("XWarpExpression"))?,
            y: self.expression(f.get("YWarpExpression"))?,
        };
        Ok(Action::WarpCharacter(
            WarpCharacter::new(shared, warp_columns(f)?, Some(flight)).with_absolute(point),
        ))
    }
}

fn warp_columns(f: JNode<'_>) -> Built<WarpCharacterColumns> {
    Ok(WarpCharacterColumns {
        warp_x: integer(f, "WarpX")?,
        warp_y: integer(f, "WarpY")?,
        reset_path: bool_or(f, "ResetPath", true)?,
        reset_target: bool(f, "ResetTarget")?,
        avoid_water: bool_or(f, "AvoidWaterVertically", true)?,
        avoid_blocked: bool_or(f, "AvoidBlockedTilesVertically", true)?,
        reset_pending_damage: bool_or(f, "ResetPendingDamageAtWarp", true)?,
    })
}
