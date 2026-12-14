//! The ability's firing, its souls and charges, the
//! follow-up state.

use crate::battle::data::action_binding::ActionBinding;
use crate::battle::data::failure::Failure;
use crate::battle::unit::ability_data::AbilityData;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_component;
use crate::battle::unit::character_spawns;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state as states;

use super::super::set_state;
use super::schedule_on_self;

pub fn ability_fired(w: &mut BattleWorld, me: EntityRef) {
    let ability = w.ch(me).entity.data.ability.clone().expect("a fired ability");
    let (tick, id) = (w.tick(), w.base_id(me));
    w.events.ability_fired(tick, id);
    if let Some(row) = &ability.on_activation_action {
        schedule_on_self(w, me, row);
    }
    if let Some(buff) = &ability.buff {
        let (packed, side) = (w.ch(me).entity.packed_level, w.ch(me).entity.side());
        let tick = w.tick();
        w.events.ability_buffed(tick, id, buff, ability.buff_time_ms, packed);
        let data = w.buff_data(buff);
        buff_component::apply_with_parent(w, me, data, ability.buff_time_ms, packed, Some(me), side, Some(me));
    }
    if ability.switch_lanes {
        super::super::dash::switch_lanes(w, me);
    }
    if let Some(row) = &ability.activation_spawn_character {
        character_spawns::activation_spawn(w, me, row);
    }
    if let Some(row) = &ability.area_effect_object {
        let area_effect = w.ability_area_effect(me, row);
        if ability.souls_from_deaths {
            if ability.resurrect_base_count >= 1 {
                spend_souls(w, me, &ability, area_effect);
            }
        } else if ability.resurrect_charges_expression.is_some() {
            spend_charges(w, me, &ability, area_effect);
        }
    }
    if ability.ability_state_duration_ms >= 1 {
        enter_follow_up(w, me);
    }
}

/// `count - 1` spawns after the first: the area effect's lifetime (spendSouls/spendCharges).
fn souls_lifetime(w: &mut BattleWorld, area_effect: EntityRef, count: i32) -> i32 {
    let row = w.aoe(area_effect).data.clone();
    let lifetime = row.spawn_interval_ms * (count - 1) + row.spawn_initial_delay_ms;
    w.aoe_mut(area_effect).override_lifetime(lifetime);
    lifetime
}

fn spend_souls(w: &mut BattleWorld, me: EntityRef, ability: &AbilityData, area_effect: EntityRef) {
    let souls = w.ch(me).souls;
    let count = (souls + ability.resurrect_base_count).min(ability.spawn_limit);
    let lifetime = souls_lifetime(w, area_effect, count);
    let (tick, id, ae) = (w.tick(), w.base_id(me), w.base_id(area_effect));
    w.events.souls_spent(tick, id, ae, souls, count, lifetime);
    w.ch_mut(me).souls = 0;
}

fn spend_charges(w: &mut BattleWorld, me: EntityRef, ability: &AbilityData, area_effect: EntityRef) {
    let text = ability.resurrect_charges_expression.as_deref().expect("a charges expression");
    let supplier = w.binding(me).expression(text).unwrap_or_else(|failure| match failure {
        Failure::Unsupported(refusal) => std::panic::panic_any(refusal),
        other => panic!("{other}"),
    });
    let charges = supplier.get_as_int(w);
    let count = (ability.resurrect_base_count + charges).min(ability.spawn_limit);
    let lifetime = souls_lifetime(w, area_effect, count);
    let (tick, id, ae) = (w.tick(), w.base_id(me), w.base_id(area_effect));
    w.events.souls_spent(tick, id, ae, charges, count, lifetime);
    if let Some(row) = &ability.spawn_count_reset_action {
        schedule_on_self(w, me, row);
    }
}

pub fn count_soul(w: &mut BattleWorld, me: EntityRef, dying: EntityRef) {
    let c = w.ch(me);
    // An ability with a charges expression counts no death: its souls are drained by actions.
    let Some(ability) = c.entity.data.ability.clone() else {
        return;
    };
    if !ability.souls_from_deaths || ability.resurrect_base_count <= 0 || c.clone {
        return;
    }
    if !w.followed_by_controller(me) {
        return;
    }
    let (side, souls) = (w.ch(me).entity.side(), w.ch(me).souls);
    let d = w.we(dying);
    let same_team = (d.side() & 1) == (side & 1);
    let eligible = if same_team { ability.resurrect_own_troops } else { ability.resurrect_enemies };
    if !eligible
        || d.data.ignore_resurrect
        || d.view.building
        || ability.resurrect_base_count + souls >= ability.spawn_limit
    {
        return;
    }
    w.ch_mut(me).souls += 1;
    let (tick, id, dying_id) = (w.tick(), w.base_id(me), w.base_id(dying));
    w.events.soul_counted(tick, id, dying_id, souls + 1);
}

fn enter_follow_up(w: &mut BattleWorld, me: EntityRef) {
    set_state(w, me, states::ABILITY_FOLLOW_UP);
    let countdown = w.ch(me).grid_unit().timers.ability_countdown;
    let (tick, id) = (w.tick(), w.base_id(me));
    w.events.ability_state_entered(tick, id, countdown);
}
