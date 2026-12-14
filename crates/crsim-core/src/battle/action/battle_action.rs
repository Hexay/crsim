//! An action built from an action row. The 98 action kinds are a closed enum; a
//! tree's actions live in one index arena (`ActionTree`), and an action names another by its
//! `ActionId`. The tree is immutable; runs live on `ActionInstance`.
//! Split: battle_action/dispatch.rs holds start and scheduled by kind, battle_action/defaults.rs
//! the column defaults and their per-kind overrides.

pub mod defaults;
mod dispatch;
#[cfg(test)]
pub(crate) mod probe;
#[cfg(test)]
mod tests;

pub use dispatch::{scheduled, start};

use std::collections::HashMap;

use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};

use super::action_row::ActionRow;
use crate::battle::data::cycle_reference::CycleReference;
use crate::battle::{action, spawn};

pub const ANY_PHASE: i32 = 0;

/// An action's place in its tree's arena.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ActionId(pub u32);

/// Serialized as a placeholder the census expands (crsim-conform `census::expand`).
impl Serialize for ActionId {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut m = s.serialize_map(Some(1))?;
        m.serialize_entry("$node", &self.0)?;
        m.end()
    }
}

macro_rules! actions {
    ($($(#[$m:meta])* $variant:ident($($path:ident)::+),)*) => {
        #[derive(Clone, Debug, Serialize)]
        #[serde(untagged)]
        pub enum Action {
            CycleReference(CycleReference),
            $($(#[$m])* $variant($($path)::+),)*
        }

        impl Action {
            /// The shared columns of a row's action; None for a cycle reference.
            pub fn row(&self) -> Option<&ActionRow> {
                match self {
                    Action::CycleReference(_) => None,
                    $($(#[$m])* Action::$variant(a) => Some(&a.row),)*
                }
            }
        }
    };
}

actions! {
    AbilityDelivered(action::ability_delivered::AbilityDelivered),
    AddGameObjectToContextList(action::add_game_object_to_context_list::AddGameObjectToContextList),
    AirToGround(action::air_to_ground::AirToGround),
    AliveTimer(action::alive_timer::AliveTimer),
    ArcPull(action::pull::arc_pull::ArcPull),
    AttackChain(action::attack_chain::AttackChain),
    BarbBarrelHeroReRoll(action::barb_barrel_hero_re_roll::BarbBarrelHeroReRoll),
    Berserk(action::berserk::Berserk),
    BlackboardSetInt(action::blackboard_set_int::BlackboardSetInt),
    BlowdartController(action::blowdart_controller::BlowdartController),
    BlowdartDamage(action::blowdart_damage::BlowdartDamage),
    BlowdartDartSelect(action::blowdart_dart_select::BlowdartDartSelect),
    BossBanditAbility(action::boss_bandit_ability::BossBanditAbility),
    BurstAttack(action::burst_attack::BurstAttack),
    CannonBarrage(action::cannon_barrage::CannonBarrage),
    CannonProjectileSpawn(action::cannon_projectile_spawn::CannonProjectileSpawn),
    CaptureCharacter(action::capture_character::CaptureCharacter),
    CardDeployListener(action::card_deploy_listener::CardDeployListener),
    ChainProjectileAttack(action::chain_projectile_attack::ChainProjectileAttack),
    ChampionAbility(action::champion_ability::ChampionAbility),
    ChangeGameObjectData(action::change_game_object_data::ChangeGameObjectData),
    ChefCooking(action::chef_cooking::ChefCooking),
    ClaimLocks(action::pull::claim_locks::ClaimLocks),
    Clone(action::clone::Clone),
    CollectFriends(action::collect_friends::CollectFriends),
    ContextToVariable(action::context_to_variable::ContextToVariable),
    Counter(action::counter::Counter),
    CreateParallelProjectiles(action::create_parallel_projectiles::CreateParallelProjectiles),
    DamagingPushBack(action::damaging_push_back::DamagingPushBack),
    DashingAttackChain(action::dashing_attack_chain::DashingAttackChain),
    DealDamage(action::deal_damage::DealDamage),
    DoPushbackFromInstigator(action::do_pushback_from_instigator::DoPushbackFromInstigator),
    ExecutionerEvoProjectile(action::executioner_evo_projectile::ExecutionerEvoProjectile),
    Filter(action::filter::Filter),
    FilterByEnemy(action::filter_by_enemy::FilterByEnemy),
    FlipFlop(action::flip_flop::FlipFlop),
    GhostEvo(action::ghost_evo::GhostEvo),
    GhostEvoSummon(action::ghost_evo::GhostEvoSummon),
    GiantBufferBuff(action::giant_buffer_buff::GiantBufferBuff),
    GoblinDrillEvoRelocate(action::goblin_drill_evo_relocate::GoblinDrillEvoRelocate),
    GoblinHutLifeState(action::goblin_hut_life_state::GoblinHutLifeState),
    GoblinsteinAbility(action::goblinstein_ability::GoblinsteinAbility),
    GroundToAir(action::ground_to_air::GroundToAir),
    Group(action::group::Group),
    Heal(action::heal::Heal),
    Hide(action::hide::Hide),
    HunterNetAttack(action::hunter_net_attack::HunterNetAttack),
    InertAction(action::inert_action::InertAction),
    Interval(action::interval::Interval),
    Kill(action::kill::Kill),
    Morph(action::morph::Morph),
    Knockback(action::knockback::Knockback),
    LaserBall(action::laser_ball::LaserBall),
    RampingBeamAttack(action::ramping_beam::RampingBeamAttack),
    LumberjackGhostWait(action::lumberjack_ghost_wait::LumberjackGhostWait),
    MegaKnightUppercut(action::mega_knight_uppercut::MegaKnightUppercut),
    MegaMinionHeroAbility(action::mega_minion_hero_ability::MegaMinionHeroAbility),
    MirroredExtraSpell(action::mirrored_extra_spell::MirroredExtraSpell),
    MusketeerSnipe(action::musketeer_snipe::MusketeerSnipe),
    OverrideAbilityButtonState(action::override_ability_button_state::OverrideAbilityButtonState),
    OverrideProjectileSpeed(action::override_projectile_speed::OverrideProjectileSpeed),
    PlayAnimationIfHasTarget(action::play_animation_if_has_target::PlayAnimationIfHasTarget),
    PopBalloons(action::pop_balloons::PopBalloons),
    ProjectileDeflected(action::projectile_deflected::ProjectileDeflected),
    ReadyChampionAbility(action::ready_champion_ability::ReadyChampionAbility),
    ResetPath(action::reset_path::ResetPath),
    ResetTarget(action::reset_target::ResetTarget),
    RollingProjectile(action::rolling_projectile::RollingProjectile),
    RunActionAtHealth(action::run_action_at_health::RunActionAtHealth),
    RunActionOnInstigatorDeath(action::run_action_on_instigator_death::RunActionOnInstigatorDeath),
    RunActionOnShooter(action::run_action_on_shooter::RunActionOnShooter),
    RunActionOnTroopDestroyed(action::run_action_on_troop_destroyed::RunActionOnTroopDestroyed),
    RunIfGameObjectExists(action::run_if_game_object_exists::RunIfGameObjectExists),
    RunIfInstigatorMatches(action::run_if_instigator_matches::RunIfInstigatorMatches),
    RunIfUnitGroupContains(action::run_if_unit_group_contains::RunIfUnitGroupContains),
    RunOnAttached(action::run_on_attached::RunOnAttached),
    RunOnCardDeploy(action::run_on_card_deploy::RunOnCardDeploy),
    RunOnContext(action::pull::run_on_context::RunOnContext),
    RunOnInstigator(action::run_on_instigator::RunOnInstigator),
    RunOnMatchingUnitsInGroup(action::run_on_matching_units_in_group::RunOnMatchingUnitsInGroup),
    RunOnResolvedObjects(action::run_on_resolved_objects::RunOnResolvedObjects),
    Select(action::select::Select),
    SetAttackSequenceIndex(action::set_attack_sequence_index::SetAttackSequenceIndex),
    SetCharacterLevel(action::set_character_level::SetCharacterLevel),
    SetIndicatorOnTarget(action::set_indicator_on_target::SetIndicatorOnTarget),
    SetInstantHit(action::set_instant_hit::SetInstantHit),
    SetShield(action::set_shield::SetShield),
    SetTargetFromContext(action::set_target_from_context::SetTargetFromContext),
    SetVariable(action::set_variable::SetVariable),
    ShapeSelector(action::shape_selector::ShapeSelector),
    SoulDrain(action::soul_drain::SoulDrain),
    SpawnAreaEffect(spawn::spawn_area_effect::SpawnAreaEffect),
    SpawnBuff(action::spawn_buff::SpawnBuff),
    SpawnCharacters(spawn::spawn_characters::SpawnCharacters),
    SpawnGuard(action::spawn_guard::SpawnGuard),
    SpawnProjectile(spawn::spawn_projectile::SpawnProjectile),
    SpawnResetableAreaEffect(action::spawn_resetable_area_effect::SpawnResetableAreaEffect),
    TakeDamage(action::take_damage::TakeDamage),
    TargetIndicatorAttack(action::target_indicator_attack::TargetIndicatorAttack),
    Taunt(action::taunt::Taunt),
    TimerQuest(action::timer_quest::TimerQuest),
    UseAbility(action::use_ability::UseAbility),
    WaitToActivate(action::wait_to_activate::WaitToActivate),
    WarpCharacter(action::warp_character::WarpCharacter),
    WithDuration(action::with_duration::WithDuration),
    WriteInstigatorInfoToContext(action::write_instigator_info_to_context::WriteInstigatorInfoToContext),
    WriteResolverResultToContext(action::write_resolver_result_to_context::WriteResolverResultToContext),
    #[cfg(test)]
    Probe(action::battle_action::probe::Probe),
}

impl Action {
    /// `name()`: the row's name, or the name a cycle reference stands for.
    pub fn name(&self) -> &str {
        match self {
            Action::CycleReference(c) => &c.name,
            other => &other.row().expect("a row action").name,
        }
    }
}

/// One built tree: its actions in build order, and each row's action by name (what a
/// CycleReference answers as once its row is built).
#[derive(Clone, Debug, Default)]
pub struct ActionTree {
    nodes: Vec<Action>,
    built: HashMap<String, ActionId>,
}

impl ActionTree {
    pub fn push(&mut self, action: Action) -> ActionId {
        let id = ActionId(u32::try_from(self.nodes.len()).expect("fewer than 2^32 actions"));
        self.nodes.push(action);
        id
    }

    pub(crate) fn mark_built(&mut self, name: &str, id: ActionId) {
        self.built.insert(name.to_owned(), id);
    }

    pub fn built(&self, name: &str) -> Option<ActionId> {
        self.built.get(name).copied()
    }

    pub fn get(&self, id: ActionId) -> &Action {
        &self.nodes[id.0 as usize]
    }

    /// The action an id stands for, a cycle reference answering as the row it names.
    pub fn resolve(&self, id: ActionId) -> ActionId {
        match self.get(id) {
            Action::CycleReference(c) => self
                .built(&c.name)
                .unwrap_or_else(|| panic!("{} is used before it is built", c.name)),
            _ => id,
        }
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}

/// A value built with its action tree: an action's id, or a record that holds actions.
#[derive(Clone, Debug)]
pub struct InTree<T> {
    pub tree: ActionTree,
    pub value: T,
}
