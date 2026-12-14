//! ActionRows: spawnBuff, shapeSelector, cannonBarrage, cannonProjectileSpawn,
//! resetableAreaEffect and aliveTimer.

use crsim_tables::JNode;

use super::super::build::Build;
use super::super::fields::{bool, bool_or, integer, integer_or, ints, row_name, sets, text};
use super::super::reads;
use super::{non_null, present_text};
use crate::battle::replay::npc_deck::bracket_list;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::Action;
use crate::battle::action::{
    alive_timer, cannon_barrage, cannon_projectile_spawn, shape_selector, spawn_buff,
    spawn_resetable_area_effect,
};
use crate::battle::data::failure::{Built, Failure};

/// The spawn columns a buff spawn reads.
const BUFF_SPAWN_READS: [&str; 5] = [
    "SpawnData",
    "SpawnType",
    "SpawnTime",
    "ParentGOAsSource",
    "InstigatorAsBuffController",
];

impl Build<'_> {
    /// A buff spawn row's columns: the buff (an inline one is the buff row of its Name), its time,
    /// whether the owner is the source and whether the source is the buff's parent. Refused: any
    /// other spawn column, a buff the battle does not model, one its parent controls without the
    /// source as its parent, and a time below 1.
    pub(in super::super) fn spawn_buff(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let spawn_columns = reads::reads("ActionSpawn").expect("spawnColumns()");
        for column in f.field_names() {
            if spawn_columns.contains(&column) && !BUFF_SPAWN_READS.contains(&column) {
                return Err(Failure::unsupported(format!(
                    "{name} spawns a buff and sets {column}, which is not modelled"
                )));
            }
        }
        let data = f.path("SpawnData");
        let buff = if data.is_object() {
            data.path("Name").as_text()
        } else {
            data.as_text()
        };
        let record = self.records().buff(&buff)?;
        if !record.unmodelled_columns.is_empty() {
            return Err(Failure::unsupported(format!(
                "{name} spawns {buff}, which sets columns not modelled: {}",
                bracket_list(&record.unmodelled_columns)
            )));
        }
        let source_as_parent = bool(f, "InstigatorAsBuffController")?;
        // Without InstigatorAsBuffController a buff its parent controls takes the owner as its
        // parent, which no reference holds.
        if (record.controlled_by_parent && !source_as_parent) || integer(f, "SpawnTime")? < 1 {
            return Err(Failure::unsupported(format!(
                "{name} spawns a buff its parent controls or for no time, which is not modelled"
            )));
        }
        let spawn_time = integer(f, "SpawnTime")?;
        let parent_go_as_source = bool(f, "ParentGOAsSource")?;
        Ok(Action::SpawnBuff(spawn_buff::SpawnBuff::new(
            shared,
            buff,
            spawn_time,
            parent_go_as_source,
            source_as_parent,
        )))
    }

    /// A shape selector's columns; its circle's CheckOrigin narrows what its query found to the
    /// objects whose centre lies within it. Refused: a bounded wait, a score by maximum hit
    /// points, fewer actions than delays, a singleton, a next action, no filter, and a shape that
    /// is not a circle.
    pub(in super::super) fn shape_selector(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        for column in ["MaxWaitTimeForTarget", "Singleton", "NextAction"] {
            if sets(f, column) {
                return Err(Failure::unsupported(format!(
                    "{name} is a shape selector that sets {column}, which is not modelled"
                )));
            }
        }
        if text(f, "TargetFilter", "")?.is_empty() {
            return Err(Failure::unsupported(format!(
                "{name} is a shape selector without a filter, which is not modelled"
            )));
        }
        let mode = text(f, "TargetSelectionMode", "HighestCurrentHpIncludeShields")?;
        let selection = match mode.as_str() {
            "HighestCurrentHp" => shape_selector::HIGHEST_CURRENT_HP,
            "HighestCurrentHpIncludeShields" => shape_selector::HIGHEST_CURRENT_HP_INCLUDE_SHIELDS,
            "Closest" => shape_selector::CLOSEST,
            _ => {
                return Err(Failure::unsupported(format!(
                    "{name} is a shape selector that scores by {mode}, which is not modelled"
                )));
            }
        };
        let delays = ints(f, "Delays")?;
        // Each action is built for the object it is scheduled on, whose expressions it may ask.
        let actions: Vec<String> = f
            .path("Actions")
            .elements()
            .map(|r| {
                if r.is_object() {
                    r.path("action").as_text()
                } else {
                    r.as_text()
                }
            })
            .collect();
        if actions.len() < delays.len() {
            return Err(Failure::unsupported(format!(
                "{name} is a shape selector with fewer actions than delays, which is not modelled"
            )));
        }
        let columns = shape_selector::Columns {
            once_per_target: bool_or(f, "OncePerTarget", true)?,
            target_selection_mode: selection,
            target_filter: self.records().filter(&present_text(f, "TargetFilter"))?,
            shape_radius: self.records().circle_radius(&text(f, "Shape", "")?)?,
            check_origin: self
                .records()
                .circle_checks_origin(&text(f, "Shape", "")?)?,
            delays_ms: delays,
            actions,
            wait_for_target: bool_or(f, "WaitForTarget", false)?,
            pause_tags: self.tags(f, "PauseTags")?,
            action_on_self_left: row_name(f.get("ActionOnSelfWhenTriggeredLeft")),
            action_on_self_right: row_name(f.get("ActionOnSelfWhenTriggeredRight")),
            action_on_self: row_name(f.get("ActionOnSelfWhenTriggered")),
            parent_as_instigator_for_self_actions: bool(f, "ParentAsInstigatorForSelfActions")?,
            on_finished_action: row_name(f.get("OnFinishedAction")),
        };
        Ok(Action::ShapeSelector(shape_selector::ShapeSelector::new(
            shared, columns,
        )))
    }

    /// A barrage's columns. Refused: a bomb without an absolute, non-negative offset across the
    /// arena, and an area effect a bomb names that the battle does not model.
    pub(in super::super) fn cannon_barrage(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        self.refuse_unread(name, f, true, false, false)?;
        let vertical = ints(f, "BombVerticalOffsets")?;
        let absolute = ints(f, "BombAbsoluteHorizontalOffsets")?;
        let areas: Vec<String> = f
            .path("BombAreaEffectObjects")
            .elements()
            .map(|a| a.as_text())
            .collect();
        let bombs = vertical
            .len()
            .min(ints(f, "BombHorizontalOffsets")?.len().min(areas.len()));
        for i in 0..bombs {
            if i >= absolute.len() || absolute[i] < 0 {
                return Err(Failure::unsupported(format!(
                    "{name} places a bomb by its relative offset, which is not modelled"
                )));
            }
            let unmodelled = &self.records().area_effect(&areas[i])?.unmodelled_columns;
            if !unmodelled.is_empty() {
                return Err(Failure::unsupported(format!(
                    "{name} drops {}, which sets columns not modelled: {}",
                    areas[i],
                    bracket_list(unmodelled)
                )));
            }
        }
        Ok(Action::CannonBarrage(cannon_barrage::CannonBarrage::new(
            shared,
            vertical[..bombs].to_vec(),
            absolute[..bombs].to_vec(),
            areas[..bombs].to_vec(),
        )))
    }

    /// A bomb drop's columns: its projectile, which must be modelled and must not home, and its
    /// height. Its next action is read as any row's; the other shared columns are refused.
    pub(in super::super) fn cannon_projectile_spawn(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        for column in [
            "GameTagsToSet",
            "Singleton",
            "ExecuteIfTrue",
            "ActionPausedIfTrue",
            "ForceStopIfTrue",
            "ActionDelay",
            "UpdatePhase",
        ] {
            if sets(f, column) {
                return Err(Failure::unsupported(format!(
                    "{name}, an ActionCannonProjectileSpawn, sets {column}, which is not modelled"
                )));
            }
        }
        let projectile = text(f, "BombProjectile", "")?;
        if projectile.is_empty() {
            return Err(Failure::unsupported(format!(
                "{name} drops no projectile, which is not modelled"
            )));
        }
        let record = self.records().projectile(&projectile)?;
        if !record.unmodelled_columns.is_empty() {
            return Err(Failure::unsupported(format!(
                "{name} drops {projectile}, which sets columns not modelled: {}",
                bracket_list(&record.unmodelled_columns)
            )));
        }
        if record.homing {
            return Err(Failure::unsupported(format!(
                "{name} drops a homing projectile, which is not modelled"
            )));
        }
        let height = integer(f, "BombZOffset")?;
        Ok(Action::CannonProjectileSpawn(
            cannon_projectile_spawn::CannonProjectileSpawn::new(shared, projectile, height),
        ))
    }

    /// A resetable area effect's columns, its stay -1 (no cut) when left out. A row that destroys
    /// its area effect while its owner's combat is disabled is refused.
    pub(in super::super) fn resetable_area_effect(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        self.refuse_unread(name, f, false, false, false)?;
        if bool_or(f, "StopAeoIfParentHasCombatDisabled", false)? {
            return Err(Failure::unsupported(format!(
                "{name} destroys its area effect while its owner's combat is disabled, which is not modelled"
            )));
        }
        let area_effect = present_text(f, "Aeo");
        let offset_x = integer(f, "OffsetX")?;
        let offset_y = integer(f, "OffsetY")?;
        let stay = integer_or(f, "StayAliveAfterParentDiesDuration", -1)?;
        Ok(Action::SpawnResetableAreaEffect(
            spawn_resetable_area_effect::SpawnResetableAreaEffect::new(
                shared,
                area_effect,
                offset_x,
                offset_y,
                stay,
            ),
        ))
    }

    /// Actions run at ages, repeats allowed when left out; an action that is not an effect is
    /// refused.
    pub(in super::super) fn alive_timer(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        self.refuse_unread(name, f, true, false, false)?;
        for reference in f.path("Actions").elements() {
            let action = reference.path("action").as_text();
            if !self.rows.plays_effect(&action)? {
                return Err(Failure::unsupported(format!(
                    "{name} runs {action} at an age, which is not an effect, not modelled"
                )));
            }
        }
        let ages = ints(f, "AliveTimeList")?;
        let actions = non_null(self.actions(f.get("Actions"))?);
        let allow_repeat = bool_or(f, "AllowRepeatAction", true)?;
        Ok(Action::AliveTimer(alive_timer::AliveTimer::new(
            shared,
            ages,
            actions,
            allow_repeat,
        )))
    }
}
