//! The row swap's and the attack's refusals.

use crate::battle::data::client_17_456;
use crate::battle::unit::attack_sequence::AttackSequence;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::unit_data::UnitData;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::r#move::movement_state::MovementState;

use super::{landed_by_run, lifted_by_run};

pub(super) fn refuse_swap(w: &mut BattleWorld, me: EntityRef, next: &UnitData) {
    let current = w.ch(me).entity.data.clone();
    // 17.456: libg reads the dash columns off the live row.
    let libg = w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()));
    let breaks_down = !current.building
        && current.speed != 0
        && current.life_time_ms == 0
        && next.building
        && next.speed == 0
        && next.life_time_ms > 0;
    let starts_lifetime = !current.building
        && !next.building
        && current.speed != 0
        && next.speed != 0
        && current.life_time_ms == 0
        && next.life_time_ms > 0;
    let same_flight = current.air && next.air && current.flying_height == next.flying_height;
    let lifted_to_flight = !current.air && next.air && !next.fly_direct_paths && lifted_by_run(w, me);
    let landed_from_flight =
        current.air && !next.air && !current.fly_direct_paths && landed_by_run(w, me);
    let building_to_building = current.building
        && next.building
        && !current.has_movement_component()
        && !next.has_movement_component()
        && current.life_time_ms == 0
        && next.life_time_ms == 0;
    let has_movement = w.ch(me).entity.has_movement_component();
    let builds_movement = !current.building
        && !next.building
        && !current.air
        && !next.air
        && !has_movement
        && next.has_movement_component();
    let ends_lifetime = !current.building
        && !next.building
        && current.life_time_ms > 0
        && next.life_time_ms == 0;
    let state = w.ch(me).entity.view.state;
    let drops_ability = current.ability.is_some() && next.ability.is_none() && state != states::CASTING;
    let deployed =
        state != states::DEPLOYING && state != states::WAITING_TO_DEPLOY && state != states::CLONE_SETUP;
    let same_jump = current.jump_enabled
        && next.jump_enabled
        && current.jump_height == next.jump_height
        && current.jump_speed == next.jump_speed;
    let casts_without_striking =
        state == states::CASTING && next.ability.as_ref().is_none_or(|a| !a.keep_current_target);
    let charge_given_up =
        super::super::charge_progress(w, me) < MovementState::CHARGE_COMPLETE || casts_without_striking;
    let override_charge = w.ch(me).entity.buffs.override_charge_range();
    let drops_charge_and_jump = next.charge_range == 0
        && !next.jump_enabled
        && override_charge == 0
        && state != states::JUMPING
        && charge_given_up;
    // Gotcha: value equality on the AbilityData records, which have no PartialEq, so the
    // derived Debug renderings (every field) stand in for it.
    let same_ability = format!("{:?}", current.ability) == format!("{:?}", next.ability);
    let refused = if (next.air || current.air) && !same_flight && !lifted_to_flight && !landed_from_flight
        || (current.building || next.building) && !breaks_down && !building_to_building
    {
        Some("a building or a flying row")
    } else if !breaks_down && !builds_movement && (current.speed == 0) != (next.speed == 0) {
        Some("a movement component built or freed")
    } else if !breaks_down
        && !starts_lifetime
        && !ends_lifetime
        && (current.life_time_ms != 0 || next.life_time_ms != 0)
    {
        Some("a lifetime")
    } else if current.spawn_character.is_some() || next.spawn_character.is_some() {
        Some("a spawner")
    } else if current.rarity != next.rarity {
        Some("a level packed against another rarity")
    } else if current.deploy_time_ms != next.deploy_time_ms && !deployed {
        Some("another deploy time")
    } else if !same_ability && !drops_ability {
        Some("another ability")
    } else if !drops_charge_and_jump
        && (current.charge_range != 0
            || next.charge_range != 0
            || override_charge != 0
            || (current.jump_enabled || next.jump_enabled) && !same_jump)
    {
        Some("a charge or a river jump")
    } else if (current.dash_cooldown != 0 || next.dash_cooldown != 0) && !same_dash(&current, next) && !libg {
        Some("a dash")
    } else if libg && current.dash_count != next.dash_count {
        Some("another dash count")
    } else {
        None
    };
    if let Some(refused) = refused {
        crate::refuse!(
            "{} taking {} asks for {}, which is not modelled",
            w.ch(me).entity.name(),
            next.name,
            refused
        );
    }
}

/// Rows whose dash columns all match keep the dash as it runs (Berserker_crazy_2 and its bearform, craft MED).
fn same_dash(a: &UnitData, b: &UnitData) -> bool {
    let dash = |d: &UnitData| {
        (
            [
                d.dash_cooldown, d.dash_min_range, d.dash_max_range, d.dash_damage, d.dash_radius,
                d.dash_push_back, d.dash_landing_time_ms, d.dash_constant_time_ms,
                d.dash_immune_to_damage_time_ms, d.dash_count, d.dash_secondary_range, d.back_dash_radius,
            ],
            d.dash_to_target_radius,
            d.on_after_dash_action.clone(),
        )
    };
    dash(a) == dash(b)
}

/// `client_17_456`: an entry action runs once per hit of a multi-target attack.
pub fn refuse_attack(data: &UnitData, client_17_456: bool) {
    let sequence = &data.attack_sequence;
    let windowed = sequence.mode == AttackSequence::MODE_HITTIME;
    let looped = sequence.mode == AttackSequence::MODE_STATIC_LOOP;
    let manual = sequence.mode == AttackSequence::MODE_MANUAL;
    let mut refused: Option<String> = None;
    if sequence.mode != AttackSequence::MODE_NONE && !windowed && !looped && !manual {
        refused = Some(format!("an attack sequence whose mode {} moves the index itself", sequence.mode));
    } else if !sequence.replaces_attack() {
        for entry in &sequence.entries {
            if entry.do_attack_action.is_none() {
                continue;
            }
            if windowed || manual || data.charge_range != 0 {
                refused = Some(
                    "an attack sequence entry's action in a continuous-damage attacker or on a \
                     charging row"
                        .to_string(),
                );
            } else if !client_17_456 && (data.multiple_targets >= 2 || data.buff_on_damage.is_some()) {
                refused = Some(
                    "an attack sequence entry's action in a sequence of one on a multi-target \
                     attacker or beside a buff on damage"
                        .to_string(),
                );
            }
        }
    } else {
        // libg: a Manual entry's action replaces its hit, and its VariableDamageTime is inert.
        let manual_ported = manual && client_17_456;
        for index in 0..sequence.order.len() as i32 {
            let entry = sequence.entry_at(index);
            let acts = entry.do_attack_action.is_some();
            if !windowed && !manual_ported && entry.overrides_more() {
                refused = Some(
                    "an attack sequence entry's variable damage time outside a timer-driven mode"
                        .to_string(),
                );
            } else if acts
                && (windowed || manual && !client_17_456 || entry.projectile.is_some() || data.charge_range != 0)
            {
                refused = Some(
                    "an attack sequence entry's action with a projectile, in a continuous-damage \
                     attacker or on a charging row"
                        .to_string(),
                );
            }
        }
    }
    if refused.is_none() && data.charge_range != 0 && data.has_projectile() {
        refused = Some("a charge on a unit that fires, whose charged shot is not established".to_string());
    }
    if let Some(refused) = refused {
        crate::refuse!("{} has {}, not modelled", data.name, refused);
    }
}
