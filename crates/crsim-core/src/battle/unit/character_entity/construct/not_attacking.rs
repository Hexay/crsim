//! The buff while not attacking (start, section, hit).

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_component;
use crate::battle::unit::character_entity::{
    HIT_NOT_ATTACKING_MS, NOT_ATTACKING_BUFF_TIME_MS, START_BUFF_TIME_MS, TARGETING_SLOT,
};
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::target::range_test;

pub(super) fn start_not_attacking(w: &mut BattleWorld, me: EntityRef) {
    let data = w.ch(me).entity.data.clone();
    if data.buff_when_not_attacking.is_none() {
        return;
    }
    if data.start_with_buff_when_not_attacking {
        w.not_attacking_buff(me, START_BUFF_TIME_MS);
    } else {
        w.ch_mut(me).not_attacking_timer_ms = data.buff_when_not_attacking_time_ms;
    }
}

pub fn not_attacking_section(w: &mut BattleWorld, me: EntityRef) {
    let Some(buff) = w.ch(me).entity.data.buff_when_not_attacking.clone() else {
        return;
    };
    let c = w.ch(me);
    if c.entity.view.state == states::ATTACKING {
        if c.entity.buffs.carries(&buff) && c.not_attacking_timer_ms >= 1 {
            let c = w.ch_mut(me);
            c.not_attacking_timer_ms -= HIT_NOT_ATTACKING_MS;
            if c.not_attacking_timer_ms <= 0 {
                c.not_attacking_timer_ms = 0;
                buff_component::remove_row(w, me, &buff);
            }
        }
        return;
    }
    let t = &c.entity.targeting;
    let reference = if c.entity.base.is_active(TARGETING_SLOT) { t.reference } else { None };
    if let Some(reference) = reference {
        let held = if c.entity.data.buff_when_not_attacking_use_attack_range {
            range_test::reference_in_range(t, reference, 0, w)
        } else {
            range_test::touch(t, reference, w)
        };
        if held {
            return;
        }
    }
    if c.entity.buffs.carries(&buff) {
        return;
    }
    if c.not_attacking_timer_ms > 0 || c.entity.view.delay == 0 {
        let c = w.ch_mut(me);
        c.not_attacking_timer_ms -= HIT_NOT_ATTACKING_MS;
        if c.not_attacking_timer_ms <= 0 {
            c.not_attacking_timer_ms = 0;
            w.not_attacking_buff(me, NOT_ATTACKING_BUFF_TIME_MS);
        }
    }
}

pub fn hit_allowed(w: &mut BattleWorld, me: EntityRef) {
    let c = w.ch_mut(me);
    if c.entity.data.buff_when_not_attacking.is_some() {
        c.not_attacking_timer_ms = HIT_NOT_ATTACKING_MS;
    }
}
