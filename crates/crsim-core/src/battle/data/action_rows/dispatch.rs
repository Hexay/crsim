//! Build.buildRow's switch: a row's class type picks its builder. Every builder takes the row's
//! name, its shared columns and its fields, in that order.

use crsim_tables::JNode;

use super::build::Build;
use super::fields::lasting;
use super::reads;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::Action;
use crate::battle::action::inert_action::InertAction;
use crate::battle::data::client_17_456;
use crate::battle::data::failure::{Built, Failure};

impl Build<'_> {
    pub(super) fn dispatch(
        &mut self,
        name: &str,
        kind: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let (n, s) = (name, shared);
        match kind {
            "ActionGroup" => self.group(n, s, f),
            "ActionWriteInstigatorInfoToContext" => self.write_instigator_info(n, s, f),
            "ActionWriteResolverResultToContext" => self.write_resolver_result(n, s, f),
            "ActionBlackboardSetInt" => self.blackboard_set_int(n, s, f),
            "ActionContextToVariable" => self.context_to_variable(n, s, f),
            "ActionSelect" => self.select(n, s, f),
            "ActionFilter" => self.filter(n, s, f),
            "ActionRunOnInstigator" => self.run_on_instigator(n, s, f),
            "ActionRunActionOnShooter" => self.run_action_on_shooter(n, s, f),
            "ActionWaitToActivate" => self.wait_to_activate(n, s, f),
            "ActionWithDuration" => self.with_duration(n, s, f),
            "ActionEnabbleHPBarConditionForDuration" => self.hp_bar_for_duration(n, s, f),
            "ActionActivateOnCardDeploy" => self.card_deploy_listener(n, s, f),
            "ActionRunOnCardDeploy" => self.run_on_card_deploy(n, s, f),
            "ActionChampionAbilityData" => self.champion_ability(n, s, f),
            "ActionOverrideAbilityButtonState" => self.override_ability_button_state(n, s, f),
            "ActionReadyChampionAbility" => self.ready_champion_ability(n, s, f),
            "ActionRunActionIfUnitGroupContains" => self.run_if_unit_group_contains(n, s, f),
            "ActionRunOnMatchingUnitsInGroup" => self.run_on_matching_units_in_group(n, s, f),
            "ActionTimerQuest" | "ActionMiniPekkaHeroQuest" => self.timer_quest(n, s, f),
            "ActionGoblinsteinAbility" => self.goblinstein_ability(n, s, f),
            "ActionInterval" => self.interval(n, s, f),
            "ActionFlipFlop" => self.flip_flop(n, s, f),
            "ActionSetVariable" => self.set_variable(n, s, f),
            "ActionOverrideProjectileSpeed" => self.override_projectile_speed(n, s, f),
            "ActionSetShield" => self.set_shield(n, s, f),
            "ActionSetInstantHit" => self.set_instant_hit(n, s, f),
            "ActionRunActionAtHealth" => self.run_action_at_health(n, s, f),
            "ActionHeal" => self.heal(n, s, f),
            "ActionKill" => self.kill(n, s, f),
            "ActionSetAttackSequenceIndex" => self.set_attack_sequence_index(n, s, f),
            "ActionTaunt" => self.taunt(n, s, f),
            "ActionLumberjackGhostWaitUntilLooseBuff" => self.lumberjack_ghost_wait(n, s, f),
            "ActionLaserBall" => self.laser_ball(n, s, f),
            "ActionSpawnGuard" => self.spawn_guard(n, s, f),
            "ActionBossBanditAbility" => self.boss_bandit_ability(n, s, f),
            "ActionGhostEvoAction" => self.ghost_evo(n, s, f),
            "ActionGhostEvoSpawnSummon" => self.ghost_summon(n, s, f),
            "ActionWarpCharacter" => self.warp_character(n, s, f),
            "ActionSetIndicatorOnTarget" => self.set_indicator_on_target(n, s, f),
            "ActionMegaMinionHeroAbility" => self.mega_minion_hero_ability(n, s, f),
            "ActionTargetIndicatorAttack" => self.target_indicator_attack(n, s, f),
            "ActionRunActionListOnObjectsInShapeWithPrio" => self.shape_selector(n, s, f),
            "ActionAirToGround" => self.air_to_ground(n, s, f),
            "ActionGroundToAir" => self.ground_to_air(n, s, f),
            "ActionRunOnAttached" => self.run_on_attached(n, s, f),
            "ActionRunActionOnResolvedGameObjects" => self.resolved_objects(n, s, f),
            "ActionClaimLocksOnResolvedGameObjects" => self.claim_locks(n, s, f),
            "ActionRunActionOnObjectsInContext" => self.run_on_context(n, s, f),
            "ActionArcPullToPosition" => self.arc_pull(n, s, f),
            "ActionResetPath" => self.reset_path(n, s, f),
            "ActionResetTarget" => self.reset_target(n, s, f),
            "ActionAbilityDelivered" => self.ability_delivered(n, s, f),
            "ActionUseAbility" => self.use_ability(n, s, f),
            "ActionProjectileDeflected" => self.projectile_deflected(n, s, f),
            "ActionBarbBarrelHeroReRoll" => self.barb_barrel_re_roll(n, s, f),
            "ActionMegaKnightUppercut" => self.uppercut(n, s, f),
            "ActionKnockback" => self.knockback(n, s, f),
            "ActionDoPushbackFromInstigator" => self.pushback_from_instigator(n, s, f),
            "ActionGoblinDrillEvoRelocate" => self.goblin_drill_relocate(n, s, f),
            "ActionDamagingPushBack" => self.damaging_push_back(n, s, f),
            "ActionCannonBarrage" => self.cannon_barrage(n, s, f),
            "ActionCannonProjectileSpawn" => self.cannon_projectile_spawn(n, s, f),
            "ActionSpawnResetableAeO" => self.resetable_area_effect(n, s, f),
            "ActionFilterByEnemy" => self.filter_by_enemy(n, s, f),
            "ActionAeoRunActionAtAliveTimer" => self.alive_timer(n, s, f),
            "ActionChangeGameObjectData" => self.change_game_object_data(n, s, f),
            "ActionExecutionerEvoProjectile" => self.executioner(n, s, f),
            "ActionRollingProjectile" => self.rolling_projectile(n, s, f),
            "ActionCaptureCharacter" => self.capture_character(n, s, f),
            "ActionHide" => self.hide(n, s, f),
            "ActionRunActionOnInstigatorDeath" => self.run_action_on_instigator_death(n, s, f),
            "ActionRunActionOnTroopDestroyed" => self.run_action_on_troop_destroyed(n, s, f),
            "ActionSoulDrain" => self.soul_drain(n, s, f),
            "ActionRunIfGameObjectExists" => self.run_if_game_object_exists(n, s, f),
            "ActionRunIfInstigatorMatches" => self.run_if_instigator_matches(n, s, f),
            "ActionSetCharacterLevel" => self.set_character_level(n, s, f),
            "ActionMirroredExtraSpell" => self.mirrored_extra_spell(n, s, f),
            "ActionCreateParallelProjectiles" => self.create_parallel_projectiles(n, s, f),
            "ActionCounter" => self.counter(n, s, f),
            // 16.635.8 keeps the refusal (census parity).
            "ActionDamageReaction" if client_17_456::plays(self.records().tables().version()) => {
                self.damage_reaction(s, f)
            }
            "ActionAddGameObjectToContextList" if client_17_456::plays(self.records().tables().version()) => {
                self.add_to_context_list(n, s, f)
            }
            "ActionMorph" if client_17_456::plays(self.records().tables().version()) => self.morph(n, s, f),
            "ActionRampingBeamAttack" if client_17_456::plays(self.records().tables().version()) => {
                self.ramping_beam(n, s, f)
            }
            "ActionSetTargetFromContext" if client_17_456::plays(self.records().tables().version()) => {
                self.set_target_from_context(s, f)
            }
            "ActionTakeDamage" => self.take_damage(n, s, f),
            "ActionDealDamage" => self.deal_damage(n, s, f),
            "ActionClone" => self.clone_action(n, s, f),
            "ActionSpawn" | "ActionSpawnToLocation" => self.spawn_case(n, kind, s, f),
            "ActionGiantBufferCollectFriends" => self.collect_friends(n, s, f),
            "ActionChefTower" => self.chef_cooking(n, s, f),
            "ActionGiantBufferBuff" => self.giant_buffer_buff(n, s, f),
            "ActionPlayEffect" => Ok(Action::InertAction(InertAction::with_lasting(
                s,
                lasting(n, f.get("EffectFlags"))?,
            ))),
            "ActionRunForcedAnimationOnce" | "ActionStopForcedAnimation" => {
                Ok(Action::InertAction(InertAction::new(s)))
            }
            "ActionAttackChain" => self.attack_chain(n, s, f),
            "ActionDashingAttackChain" => self.dashing_attack_chain(n, s, f),
            "ActionRunActionOnCallbackWithThreshold" => self.callback_with_threshold(n, s, f),
            // Its perform reaches only a character's presentation object and the animator.
            "ActionSetAnimationModifier" => Ok(Action::InertAction(InertAction::new(s))),
            "ActionPlayAnimationIfHasTarget" => self.play_animation_if_has_target(n, s, f),
            "ActionBurstAttack" => self.burst_attack(n, s, f),
            "ActionMusketeerSnipe" => self.musketeer_snipe(n, s, f),
            "ActionBlowdartGoblinEvoDartSelect" => self.blowdart_dart_select(n, s, f),
            "ActionBlowdartGoblinEvoController" => self.blowdart_controller(n, s, f),
            "ActionBlowdartGoblinEvoDamage" => self.blowdart_damage(n, s, f),
            "ActionChainProjectileAttack" => self.chain_projectile_attack(n, s, f),
            "ActionHunterNetAttack" => self.hunter_net_attack(n, s, f),
            "ActionBerserk" => self.berserk(n, s, f),
            "ActionGoblinHutLifeState" => self.goblin_hut_life_state(n, s, f),
            "ActionSkeletonBarrelPopBalloon" => self.pop_balloons(n, s, f),
            _ => {
                if reads::INERT.contains(&kind) {
                    return Ok(Action::InertAction(InertAction::new(s)));
                }
                Err(Failure::unsupported(format!(
                    "{name} is an {kind}, which the battle does not have"
                )))
            }
        }
    }
}
