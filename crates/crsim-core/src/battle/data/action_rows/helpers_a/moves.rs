//! ActionRows: airToGround, groundToAir, barbBarrelReRoll, goblinDrillRelocate, executioner,
//! rollingProjectile and captureCharacter.

use crsim_tables::JNode;

use super::super::build::Build;
use super::super::fields::{bool, bool_or, integer, integer_or, ints, sets};
use super::{non_null, present_text};
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::{Action, ActionId};
use crate::battle::action::{
    air_to_ground, barb_barrel_hero_re_roll, capture_character, executioner_evo_projectile,
    goblin_drill_evo_relocate, ground_to_air, rolling_projectile,
};
use crate::battle::data::client_17_456;
use crate::battle::data::failure::{Built, Failure};

impl Build<'_> {
    /// An air-to-ground row's columns, each with the loader's default. Refused: a landing action
    /// or landing end action, a path reset at landing and a next action.
    pub(in super::super) fn air_to_ground(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        for column in [
            "ActionOnLanding",
            "ActionOnLandingEnd",
            "ResetPathAtLanding",
            "NextAction",
        ] {
            if sets(f, column) {
                return Err(Failure::unsupported(format!(
                    "{name}, an air-to-ground row, sets {column}, which is not modelled"
                )));
            }
        }
        let transition = integer_or(f, "TransitionDuration", 200)?;
        let total = integer_or(f, "TotalDuration", 1000)?;
        let ground_tag_on_idle = bool_or(f, "AllowIsGroundTagOnIdle", false)?;
        let reset_path_at_end = bool_or(f, "ResetPathAtEnd", true)?;
        let on_ground = self.action(f.get("ActionOnGround"))?;
        let clone_triggers = bool_or(f, "CloneTriggersLandingActions", true)?;
        Ok(Action::AirToGround(air_to_ground::AirToGround::new(
            shared,
            transition,
            total,
            ground_tag_on_idle,
            reset_path_at_end,
            on_ground,
            clone_triggers,
        )))
    }

    /// A ground-to-air row's columns, each with the loader's default; a next action is refused.
    pub(in super::super) fn ground_to_air(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        if sets(f, "NextAction") {
            return Err(Failure::unsupported(format!(
                "{name}, a ground-to-air row, sets NextAction, which is not modelled"
            )));
        }
        let flying_height = integer_or(f, "FlyingHeight", 0)?;
        let transition = integer_or(f, "TransitionDuration", 200)?;
        let total = integer_or(f, "TotalDuration", 1000)?;
        let reset_in_air = bool_or(f, "ResetPathInAir", false)?;
        let reset_back = bool_or(f, "ResetPathWhenBackToGround", false)?;
        let to_air = self.tags(f, "GameTagsToSetOnToAirState")?;
        let on_air = self.tags(f, "GameTagsToSetOnOnAirState")?;
        let to_ground = self.tags(f, "GameTagsToSetOnToGroundState")?;
        let on_height = self.action(f.get("ActionOnFlyHeightReached"))?;
        let on_descending = self.action(f.get("ActionOnStartDescending"))?;
        let on_ground = self.action(f.get("ActionOnGround"))?;
        Ok(Action::GroundToAir(ground_to_air::GroundToAir::new(
            shared,
            flying_height,
            transition,
            total,
            reset_in_air,
            reset_back,
            to_air,
            on_air,
            to_ground,
            on_height,
            on_descending,
            on_ground,
        )))
    }

    pub(in super::super) fn barb_barrel_re_roll(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        if !f.has_non_null("ReRollProjectile") {
            return Err(Failure::unsupported(format!(
                "{name}, a reroll row, names no ReRollProjectile, which is not modelled"
            )));
        }
        let columns = barb_barrel_hero_re_roll::Columns {
            offset_y: integer_or(f, "OffsetY", 0)?,
            deploy_duration_ms: integer_or(f, "DeployDuration", 0)?,
            spawn_delay_ms: integer_or(f, "SpawnDelay", 0)?,
            re_roll_projectile: present_text(f, "ReRollProjectile"),
            rolling_tags: self.tags(f, "GameTagsToSetWhileOnReRolling")?,
            on_re_roll_start_action: self.action(f.get("OnReRollStartAction"))?,
            on_re_roll_end_action: self.action(f.get("OnReRollEndAction"))?,
            on_deflected_action: self.action(f.get("OnDeflectedAction"))?,
        };
        Ok(Action::BarbBarrelHeroReRoll(
            barb_barrel_hero_re_roll::BarbBarrelHeroReRoll::new(shared, columns),
        ))
    }

    /// The evolved Goblin Drill's relocation, StepsToMove 5 when left out. Refused: the shared
    /// columns its run does not read, a character spawned on a hide or a reappearance, and reappear
    /// actions on 16.635.8 (the refusal, census parity).
    pub(in super::super) fn goblin_drill_relocate(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        self.refuse_unread(name, f, true, false, false)?;
        for column in [
            "SpawnCharacterOnHide",
            "SpawnCharacterOnHideCounts",
            "SpawnCharacterOnReappear",
            "SpawnCharacterOnReappearCounts",
            if client_17_456::plays(self.records().tables().version()) { "" } else { "ReappearActions" },
        ] {
            if !column.is_empty() && sets(f, column) {
                return Err(Failure::unsupported(format!(
                    "{name}, a relocation, sets {column}, which is not modelled"
                )));
            }
        }
        let columns = goblin_drill_evo_relocate::Columns {
            distance_based: bool(f, "UseDistanceBasedPositioning")?,
            steps_to_move: if f.has_non_null("StepsToMove") {
                integer(f, "StepsToMove")?
            } else {
                5
            },
            hide_time_ms: integer(f, "HideTime")?,
            hide_hp_thresholds: ints(f, "HideHpThresholds")?,
            first_appear_action: self.action(f.get("FirstAppearAction"))?,
            hide_actions: non_null(self.actions(f.get("HideActions"))?),
            reappear_actions: non_null(self.actions(f.get("ReappearActions"))?),
        };
        Ok(Action::GoblinDrillEvoRelocate(
            goblin_drill_evo_relocate::GoblinDrillEvoRelocate::new(shared, columns),
        ))
    }

    /// The evolved Executioner's axe controller, its strong range 3000 when left out. Refused: a
    /// plain hit's action (hitAction) and a push below 1.
    pub(in super::super) fn executioner(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        self.refuse_unread(name, f, false, false, false)?;
        if self.action(f.get("hitAction"))?.is_some() {
            return Err(Failure::unsupported(format!(
                "{name} runs an action on a plain hit, which is not modelled"
            )));
        }
        if integer(f, "FirstStrongHitPushback")? < 1 {
            return Err(Failure::unsupported(format!(
                "{name} pushes by less than 1 on a strong hit, which is not modelled"
            )));
        }
        let damage = integer(f, "Damage")?;
        let strong_damage = integer(f, "StrongDamage")?;
        let strong_range = if f.has_non_null("StrongDamageRange") {
            integer(f, "StrongDamageRange")?
        } else {
            3000
        };
        let pushback = integer(f, "FirstStrongHitPushback")?;
        let strong_hit_action = self.action(f.get("StrongHitAction"))?;
        Ok(Action::ExecutionerEvoProjectile(
            executioner_evo_projectile::ExecutionerEvoProjectile::new(
                shared,
                damage,
                strong_damage,
                strong_range,
                pushback,
                strong_hit_action,
            ),
        ))
    }

    /// A rolling projectile's columns. Refused: the shared columns its run does not read, and a
    /// row without a filter or a buff.
    pub(in super::super) fn rolling_projectile(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        self.refuse_unread(name, f, true, false, false)?;
        for column in ["TargetFilter", "BuffOnHit"] {
            if !sets(f, column) {
                return Err(Failure::unsupported(format!(
                    "{name} rolls without {column}, which is not modelled"
                )));
            }
        }
        let columns = rolling_projectile::Columns {
            speed: integer(f, "Speed")?,
            distance_y: integer(f, "DistanceY")?,
            distance_x: integer(f, "DistanceX")?,
            radius: integer(f, "Radius")?,
            buff_on_hit: self
                .records()
                .buff(&present_text(f, "BuffOnHit"))?
                .name
                .clone(),
            buff_time_ms: integer(f, "BuffTime")?,
            target_filter: self.records().filter(&present_text(f, "TargetFilter"))?,
        };
        Ok(Action::RollingProjectile(
            rolling_projectile::RollingProjectile::new(shared, columns),
        ))
    }

    /// A capture's columns. Its four actions are built here, so a row the battle cannot take is
    /// refused as the capture is built; HeightModifier is -15000 when unset. Refused: a row
    /// without a filter, and the shared columns its run does not read.
    pub(in super::super) fn capture_character(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        // 17.456's SnowballSpell_EV1 starts its rolling projectile this way (16.635: a group).
        self.refuse_unread_but(name, f, true, false, false, true)?;
        if !sets(f, "TargetFilter") {
            return Err(Failure::unsupported(format!(
                "{name} captures without TargetFilter, which is not modelled"
            )));
        }
        let hide = self.action(f.get("HideAction"))?;
        let first = self.action(f.get("OnFirstCaptureAction"))?;
        let on_capture = self.action(f.get("OnCaptureAction"))?;
        let on_captured = self.action(f.get("ActionOnCapturedObject"))?;
        let columns = capture_character::Columns {
            capture_radius: integer(f, "CaptureRadius")?,
            number_of_units_to_capture: integer(f, "NumberOfUnitsToCapture")?,
            capture_priority: integer(f, "CapturePriority")?,
            capture_drag_time_ms: integer(f, "CaptureDragTime")?,
            hide_distance: integer(f, "HideDistance")?,
            hit_frequency_ms: integer(f, "HitFrequency")?,
            damage_per_hit: integer(f, "DamagePerHit")?,
            drag_delay_ms: integer(f, "DragDelay")?,
            time_paused_when_grabbing_ms: integer(f, "TimePausedWhenGrabbing")?,
            pull_center_offset_x: integer(f, "PullCenterOffsetX")?,
            pull_center_offset_y: integer(f, "PullCenterOffsetY")?,
            capture_cooldown_ms: integer(f, "CaptureCooldown")?,
            height_modifier: if sets(f, "HeightModifier") {
                integer(f, "HeightModifier")?
            } else {
                capture_character::DEFAULT_HEIGHT_MODIFIER
            },
            height_modifier_cap: integer(f, "HeightModifierCap")?,
            target_filter: self.records().filter(&present_text(f, "TargetFilter"))?,
            hide_action: self.name_of(hide),
            on_first_capture_action: self.name_of(first),
            on_capture_action: self.name_of(on_capture),
            action_on_captured_object: self.name_of(on_captured),
            buff_during_capture: if sets(f, "BuffDuringCapture") {
                Some(
                    self.records()
                        .buff(&present_text(f, "BuffDuringCapture"))?
                        .name
                        .clone(),
                )
            } else {
                None
            },
        };
        Ok(Action::CaptureCharacter(
            capture_character::CaptureCharacter::new(shared, columns),
        ))
    }

    /// `action == null ? null : action.name()`.
    fn name_of(&self, action: Option<ActionId>) -> Option<String> {
        action.map(|id| self.get(id).name().to_owned())
    }
}
