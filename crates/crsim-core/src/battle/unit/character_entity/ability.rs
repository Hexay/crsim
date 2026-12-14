//! Charge, the post-hook, the ability and souls.
//! Split: ability/souls.rs holds the firing, souls, charges and follow-up.

mod cast_orientation;
mod refund;
mod souls;
mod use_ability;

pub use cast_orientation::*;
pub use refund::ability_delivered;
pub use souls::*;
pub use use_ability::*;

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::entity_actions::EntityActions;
use crate::battle::unit::attack_sequence::Entry;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_instance::BuffInstance;
use crate::battle::unit::character_spawns;
use crate::battle::unit::entity_deaths;
use crate::battle::unit::world_entity::combat_gate;
use crate::battle::unit::world_events::values;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::grid_unit_state::GridUnitState;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::target::hit_queries;

use crate::battle::unit::world_entity::build_action;

use super::{prepare_route, set_state};
use super::{CharacterEntity, MOVEMENT_SLOT, TARGETING_SLOT};

impl CharacterEntity {
    /// The `unit` field, which every character with grid state has (read unchecked).
    pub(super) fn grid_unit(&self) -> &GridUnitState {
        self.unit.as_ref().expect("a character's grid unit state")
    }

    pub(super) fn grid_unit_mut(&mut self) -> &mut GridUnitState {
        self.unit.as_mut().expect("a character's grid unit state")
    }

    pub fn carry_undelivered_cost(&mut self, mana: i32) {
        if self.entity.data.building {
            crate::refuse!(
                "{} is a building paid for an ability with RefundUntilDelivered, which is not modelled",
                self.entity.name()
            );
        }
        self.undelivered_cost = mana;
    }

    pub fn ability_pending(&self) -> bool {
        self.grid_unit().timers.ability_ready
    }

    pub fn ability_warning_countdown(&self) -> i32 {
        self.grid_unit().timers.ability_warning_countdown
    }
}

/// `actionHolder().schedule(row, OWN_DELAY, false, actionHolder())`.
pub(super) fn schedule_on_self(w: &mut BattleWorld, me: EntityRef, row: &str) {
    let action = build_action(w, me, row);
    action_holder::holder_mut(w, me);
    action_holder::schedule_caused(w, me, action, OWN_DELAY, false, Some(me));
}

pub fn charge_progress(w: &BattleWorld, me: EntityRef) -> i32 {
    let c = w.ch(me);
    if c.entity.base.is_active(MOVEMENT_SLOT) {
        c.grid_unit().movement.charge_progress
    } else {
        hit_queries::NO_CHARGE
    }
}

pub fn charged_damage(w: &BattleWorld, me: EntityRef) -> i32 {
    let e = &w.ch(me).entity;
    let sequence = &e.data.attack_sequence;
    let overridden = if sequence.replaces_attack() {
        sequence.entry_at(e.targeting.attack_sequence_index).damage_special_override
    } else {
        Entry::ROW_DAMAGE
    };
    level_scaling::scale(
        &ScalingGlobals::standard(),
        if overridden == Entry::ROW_DAMAGE { e.data.damage_special } else { overridden },
        e.packed_level,
        ScalingMode::CardDamage,
        Some(&e.data.rarity),
    )
}

pub fn buff_charge_reset(w: &mut BattleWorld, me: EntityRef, instance: &BuffInstance) {
    let c = w.ch(me);
    if c.entity.data.has_projectile() {
        crate::refuse!(
            "{} takes {}, a charge range on a unit that fires, whose charged shot is not established",
            c.entity.name(),
            instance.buff.name
        );
    }
    let before = c.grid_unit().movement.charge_progress;
    reset_charge(w, me);
    let after = w.ch(me).grid_unit().movement.charge_progress;
    let (tick, id, value) = (w.tick(), w.base_id(me), values::buff_instance(w, instance));
    w.events.buff_charge_reset(tick, id, value, before, after);
}

pub fn reset_charge(w: &mut BattleWorld, me: EntityRef) {
    let c = w.ch_mut(me);
    let charges = c.entity.data.charge_range != 0 || c.entity.buffs.override_charge_range() != 0;
    c.grid_unit_mut().movement.charge_progress =
        if charges { 0 } else { MovementState::CHARGE_INACTIVE };
    // The live targeting is the entity's (see CharacterEntity::unit).
    c.entity.targeting.charge_strike = false;
}

pub fn post_hook(w: &mut BattleWorld, me: EntityRef) {
    // One list per character, cleared here, serves every step.
    let mut calls = std::mem::take(&mut w.ch_mut(me).state_calls);
    calls.clear();
    super::morph::state_visit(w, me, &mut calls);
    if calls.iter().any(|c| c == "remove") {
        entity_deaths::death_at_removal(w, me);
    }
    if calls.iter().any(|c| c == "elixir") {
        super::components::collect_elixir(w, me);
    }
    // Before the morph only because the hook refuses a row with both.
    if calls.iter().any(|c| c == "spawn_arrival") {
        crate::battle::unit::world_entity::run_deploy_pathfinding_stop_action(w, me);
    }
    if calls.iter().any(|c| c == "spawn_pathfind_morph") {
        character_spawns::morph(w, me);
    }
    if calls.iter().any(|c| c == "spawner") {
        super::components::spawner(w, me);
    }
    let tail = calls.last().is_some_and(|c| c == "visit_tail");
    w.ch_mut(me).state_calls = calls;
    if tail {
        state_tail_gate(w, me);
    }
}

pub fn state_tail_gate(w: &mut BattleWorld, me: EntityRef) {
    let c = w.ch(me);
    let on = c.entity.base.is_active(TARGETING_SLOT) && !c.deploying() && !c.waiting();
    combat_gate(w, me, on, |w| prepare_route(w, me));
}

pub fn ability_gate(w: &mut BattleWorld, me: EntityRef) -> bool {
    let c = w.ch(me);
    let Some(ability) = c.entity.data.ability.as_ref() else {
        return false;
    };
    if !c.entity.base.is_active(TARGETING_SLOT) {
        return false;
    }
    let view = &c.entity.view;
    if view.state >= states::DASHING && view.state <= states::COMPONENTS_DISABLED {
        return false;
    }
    if (view.flags & (view.flag_bits.ability_postponed() | view.flag_bits.ability_disabled())) != 0 {
        return false;
    }
    if ability.buff.is_some()
        || ability.area_effect_object.is_some()
        || ability.on_activation_action.is_some()
        || ability.switch_lanes
        || ability.activation_spawn_character.is_some()
    {
        return true;
    }
    // An ability that only dashes waits for a reference within its dash range.
    let Some(reference) = c.entity.targeting.reference.filter(|_| ability.dash_range >= 1) else {
        return false;
    };
    let target = &w.we(reference).view;
    let squared = fixed_math::squared_distance(view.x, view.y, target.x, target.y);
    // i32 wrapping arithmetic: a huge dash range wraps (the faults env reference reaches one).
    squared <= ability.dash_range.wrapping_mul(ability.dash_range)
}

pub fn leaving(w: &mut BattleWorld, me: EntityRef) {
    refund::settle_on_leaving(w, me);
    w.actions_leaving(me);
}

pub fn request_ability(w: &mut BattleWorld, me: EntityRef) {
    let c = w.ch(me);
    let Some(ability) = c.entity.data.ability.clone() else {
        return;
    };
    if !ability.unmodelled_columns.is_empty() {
        crate::refuse!(
            "{} casts {}, which sets columns the battle does not model: [{}]",
            c.entity.name(),
            ability.name,
            ability.unmodelled_columns.join(", ")
        );
    }
    // A building casts as a troop does (the Goblins hero's banner).
    if ability.switch_lanes && c.entity.data.ingame_pathfind_visible {
        crate::refuse!(
            "{} casts {} and stays visible as it routes across, which is not modelled",
            c.entity.name(),
            ability.name
        );
    }
    let now = ability_gate(w, me);
    let (tick, id) = (w.tick(), w.base_id(me));
    w.events.ability_requested(tick, id, now);
    if now {
        set_state(w, me, states::CASTING);
        let view = &mut w.ch_mut(me).entity.view;
        view.pending_flags |= view.flag_bits.ability_casted();
        return;
    }
    if let Some(pending_buff) = &ability.pending_buff {
        crate::refuse!(
            "{}'s {} is left pending with {}, which no reference holds",
            w.ch(me).entity.name(),
            ability.name,
            pending_buff
        );
    }
    let c = w.ch_mut(me);
    let view = &mut c.entity.view;
    view.pending_flags |= view.flag_bits.ability_cooldown_paused();
    c.grid_unit_mut().timers.ability_ready = true;
}

