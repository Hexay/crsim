//! ActionRows: the switch's inline cases from ActionClone to ActionSkeletonBarrelPopBalloon.

use crsim_tables::JNode;

use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::Action;
use crate::battle::action::berserk::Berserk;
use crate::battle::action::blowdart_controller::{self, BlowdartController};
use crate::battle::action::blowdart_damage::{self, BlowdartDamage};
use crate::battle::action::blowdart_dart_select::BlowdartDartSelect;
use crate::battle::action::burst_attack::{self, BurstAttack};
use crate::battle::action::clone::Clone as CloneAction;
use crate::battle::action::goblin_hut_life_state::{self, GoblinHutLifeState};
use crate::battle::action::inert_action::InertAction;
use crate::battle::action::musketeer_snipe::{self, MusketeerSnipe};
use crate::battle::action::play_animation_if_has_target::PlayAnimationIfHasTarget;
use crate::battle::action::pop_balloons::PopBalloons;
use crate::battle::data::action_rows::build::Build;
use crate::battle::data::action_rows::fields::{bool, bool_or, integer, ints, row_name, text};
use crate::battle::data::failure::{Built, Failure};

/// `f.path(column).forEach(v -> list.add(v.asText()))`.
fn texts(f: JNode<'_>, column: &str) -> Vec<String> {
    f.path(column).elements().map(|v| v.as_text()).collect()
}

impl Build<'_> {
    pub(in crate::battle::data::action_rows) fn clone_action(&mut self, _name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        let on_cloned = self.action(f.get("OnClonedAction"))?;
        let duration = if integer(f, "CloneDuration")? != 0 {
            integer(f, "CloneDuration")?
        } else {
            CloneAction::DEFAULT_CLONE_DURATION_MS
        };
        Ok(Action::Clone(CloneAction::new(shared, on_cloned, duration)))
    }

    pub(in crate::battle::data::action_rows) fn callback_with_threshold(&mut self, name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        if bool(f, "TriggerOnAttacked")? {
            return Err(Failure::unsupported(format!(
                "{name} sets TriggerOnAttacked, whose callback is not modelled"
            )));
        }
        let run = self.action(f.get("ActionToRun"))?;
        // Only an action with no run of its own, which shows something and is done.
        if let Some(run) = run {
            let action = self.get(run);
            if !matches!(action, Action::InertAction(inert) if !inert.lasting) {
                return Err(Failure::unsupported(format!(
                    "{name} sets ActionToRun to {}, whose run on a callback is not modelled",
                    action.name()
                )));
            }
        }
        Ok(Action::InertAction(InertAction::with_lasting(shared, true)))
    }

    pub(in crate::battle::data::action_rows) fn play_animation_if_has_target(&mut self, name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        // Its run is listed for as long as its owner lives and changes nothing; the columns that
        // would give such a run something to do are held by no reference.
        for column in ["GameTagsToSet", "ForceStopIfTrue", "Singleton", "NextAction"] {
            let set = f.get(column).is_some_and(|value| {
                !value.is_null()
                    && !(value.is_boolean() && !value.as_boolean())
                    && !value.as_text().is_empty()
            });
            if set {
                return Err(Failure::unsupported(format!(
                    "{name} plays an animation with {column}, which is not modelled"
                )));
            }
        }
        Ok(Action::PlayAnimationIfHasTarget(PlayAnimationIfHasTarget::new(shared)))
    }

    pub(in crate::battle::data::action_rows) fn burst_attack(&mut self, _name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        let columns = burst_attack::Columns {
            max_charge_count: integer(f, "MaxChargeCount")?,
            recharge_time_ms: integer(f, "RechargeTime")?,
            recharge_increment: integer(f, "RechargeIncrement")?,
            attack_sequence_indices: ints(f, "AttackSequenceIndices")?,
            depleted_attack_sequence_index: integer(f, "DepletedAttackSequenceIndex")?,
            no_attack_tag: self.rows.tag_mask("NO_ATTACK")?,
        };
        Ok(Action::BurstAttack(BurstAttack::new(shared, columns)))
    }

    pub(in crate::battle::data::action_rows) fn musketeer_snipe(&mut self, _name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        let columns = musketeer_snipe::Columns {
            ammo_count: integer(f, "AmmoCount")?,
            snipe_side_clip: integer(f, "SnipeSideClip")?,
            locked_target_snipe_side_clip: integer(f, "LockedTargetSnipeSideClip")?,
            snipe_max_range: integer(f, "SnipeMaxRange")?,
            snipe_min_range: integer(f, "SnipeMinRange")?,
            snipe_target_filter: self.records().filter(&text(f, "SnipeTargetFilter", "")?)?,
            ignore_pending_damage_targets: bool_or(f, "IgnorePendingDamageTargets", true)?,
            action_on_snipe: self.action(f.get("ActionOnSnipe"))?,
            action_on_out_of_ammo: self.action(f.get("ActionOnOutOfAmmo"))?,
        };
        Ok(Action::MusketeerSnipe(MusketeerSnipe::new(shared, columns)))
    }

    pub(in crate::battle::data::action_rows) fn blowdart_dart_select(&mut self, name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        let controller = self.action(f.get("ActionToTakeDataFrom"))?;
        let special = text(f, "SpecialProjectile", "")?;
        let controller = match controller {
            Some(c) if matches!(self.get(c), Action::BlowdartController(_)) && !special.is_empty() => c,
            _ => {
                return Err(Failure::unsupported(format!(
                    "{name} picks darts without a poison controller or a special dart, which is not modelled"
                )));
            }
        };
        self.records().projectile(&special)?;
        Ok(Action::BlowdartDartSelect(BlowdartDartSelect::new(shared, controller, special)))
    }

    pub(in crate::battle::data::action_rows) fn blowdart_controller(&mut self, name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        if self.action(f.get("OnStackIncrementAction"))?.is_some() {
            return Err(Failure::unsupported(format!(
                "{name} sets OnStackIncrementAction, which is not modelled"
            )));
        }
        let checks = ints(f, "StackAmountChecks")?;
        let areas = texts(f, "AeoList");
        let max_stacks = integer(f, "MaxStacks")?;
        if max_stacks < 1 || (checks.len() as i64) < i64::from(max_stacks) || areas.is_empty() {
            return Err(Failure::unsupported(format!(
                "{name} has fewer stack counts than stacks, or no area, which is not modelled"
            )));
        }
        for area in &areas {
            self.records().area_effect(area)?;
        }
        let columns = blowdart_controller::Columns {
            duration_ms: if f.has("Duration") { integer(f, "Duration")? } else { 1000 },
            crown_tower_duration_ms: if f.has("CrownTowerDuration") {
                integer(f, "CrownTowerDuration")?
            } else {
                -1
            },
            stack_amount_checks: checks,
            max_stacks,
            spawn_interval_ms: integer(f, "SpawnInterval")?,
            aeo_list: areas,
        };
        Ok(Action::BlowdartController(BlowdartController::new(shared, columns)))
    }

    pub(in crate::battle::data::action_rows) fn blowdart_damage(&mut self, name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        if self.action(f.get("OnHitAction"))?.is_some() {
            return Err(Failure::unsupported(format!(
                "{name} sets OnHitAction, which is not modelled"
            )));
        }
        let controller = row_name(f.get("ActionToGetDataFrom"));
        let controller = match controller {
            Some(c)
                if self.tables().action(&c)?.class_type == "ActionBlowdartGoblinEvoController"
                    && integer(f, "HitSpeed")? >= 1 =>
            {
                c
            }
            _ => {
                return Err(Failure::unsupported(format!(
                    "{name} deals poison without a poison controller or a hit speed, which is not modelled"
                )));
            }
        };
        let columns = blowdart_damage::Columns {
            controller,
            duration_ms: integer(f, "Duration")?,
            hit_speed_ms: integer(f, "HitSpeed")?,
            crown_tower_duration_ms: if f.has("CrownTowerDuration") {
                integer(f, "CrownTowerDuration")?
            } else {
                -1
            },
            crown_damage_multiplier: integer(f, "CrownDamageDamageMultiplier")?,
            damage_list: ints(f, "DamageList")?,
        };
        Ok(Action::BlowdartDamage(BlowdartDamage::new(shared, columns)))
    }

    pub(in crate::battle::data::action_rows) fn berserk(&mut self, name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        // The shipped rows set only their class; a delay, a phase, tags, a gate or a chained action
        // on such a run is held by no reference.
        if let Some(column) = f.field_names().find(|c| *c != "ClassType") {
            return Err(Failure::unsupported(format!(
                "{name} sets {column} on a Berserker's run, which is not modelled"
            )));
        }
        Ok(Action::Berserk(Berserk::new(shared)))
    }

    pub(in crate::battle::data::action_rows) fn goblin_hut_life_state(&mut self, _name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        let columns = goblin_hut_life_state::Columns {
            spawn_interval_ms: integer(f, "SpawnInterval")?,
            spawn_data: text(f, "SpawnData", "")?,
            spawn_number: integer(f, "SpawnNumber")?,
            spawn_offset: integer(f, "SpawnOffset")?,
            single_deploy_offset_angle: integer(f, "SingleDeployOffsetAngle")?,
            object_filter: self.records().filter(&text(f, "ObjectFilter", "")?)?,
            on_spawn_action: self.action(f.get("OnSpawnAction"))?,
            on_start_spawning_action: self.action(f.get("OnStartSpawningAction"))?,
            on_start_waiting_action: self.action(f.get("OnStartWaitingAction"))?,
            toggle_effect_tag: f.has("ToggleEffectTag").then(|| f.path("ToggleEffectTag").as_text()),
        };
        Ok(Action::GoblinHutLifeState(GoblinHutLifeState::new(shared, columns)))
    }

    pub(in crate::battle::data::action_rows) fn pop_balloons(&mut self, _name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        // The containers are read only by a singleton's second start; a row that is no singleton
        // never re-triggers its run, so its containers never drop.
        let containers = texts(f, "ContainerAeoList");
        let double_container = text(f, "OverrideKamikazeDoubleContainer", "")?;
        let total = integer(f, "TotalBalloons")?;
        let offsets_x = ints(f, "OffsetXList")?;
        let offsets_y = ints(f, "OffsetYList")?;
        Ok(Action::PopBalloons(PopBalloons::with_containers(
            shared,
            containers,
            (!double_container.is_empty()).then_some(double_container),
            total,
            offsets_x,
            offsets_y,
        )?))
    }
}
