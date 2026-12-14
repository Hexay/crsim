//! The live copies, the state, the step and the payment.

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::champion_view::ChampionView;
use crate::battle::unit::character_entity;
use crate::battle::unit::world_observer::EventValue;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;

use super::*;

fn refresh(w: &BattleWorld, ctl: &mut ChampionController) {
    ctl.champions.clear();
    if ctl.champion.is_none() {
        return;
    }
    let live = w.holder.entities();
    for i in (0..live.len()).rev() {
        if w.as_ch(live[i]).is_some() && follows(w, ctl, live[i]) {
            ctl.champions.push(live[i]);
        }
    }
}

pub(super) fn compute(w: &mut BattleWorld, ctl: &mut ChampionController) -> i32 {
    refresh(w, ctl);
    if ctl.r#override != 0 {
        ctl.state = ctl.r#override;
        return ctl.state;
    }
    if ctl.champion.is_none() {
        ctl.state = UNKNOWN;
        return ctl.state;
    }
    let side = side(w, ctl);
    let short_of_elixir = w.whole_elixir(side) < champion_ability_of(&ctl.champion).mana_cost;
    let mut pending = false;
    let mut casting = false;
    let mut disabled = false;
    for &unit in &ctl.champions {
        let c = w.ch(unit);
        let view = &c.entity.view;
        disabled |= (view.flags & view.flag_bits.ability_disabled()) != 0;
        pending |= c.ability_pending();
        casting |= c.ability_warning_countdown() > 0 && view.state == grid_entity_state::CASTING;
    }
    ctl.state = if ctl.champions.is_empty() {
        ABSENT
    } else if ctl.charges == 0 {
        ALL_CHARGES_CONSUMED
    } else if pending {
        PENDING
    } else if ctl.cooldown_ms > 0 {
        ON_COOLDOWN
    } else if short_of_elixir {
        NOT_ENOUGH_ELIXIR
    } else if casting {
        CASTING
    } else if disabled {
        DISABLED
    } else {
        READY
    };
    ctl.state
}

impl ChampionController {
    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let side = side(w, self);
        let views = w.champion_views(side);
        let elixir = w.elixir(side);
        compute(w, self);
        let before = self.cooldown_ms;
        if self.cooldown_ms >= 1 && self.state != PENDING {
            let mut paused = false;
            for &unit in &self.champions {
                let view = &w.ch(unit).entity.view;
                paused |= (view.flags & view.flag_bits.ability_cooldown_paused()) != 0;
            }
            if !paused {
                self.cooldown_ms = self.cooldown_ms.max(STEP_MS) - STEP_MS;
                if !self.champions.is_empty() && self.cooldown_ms == 0 && self.charges != 0 {
                    self.state = READY;
                }
            }
        }
        if self.trigger_ms >= 1 {
            if self.champions.is_empty() {
                w.champion_refund(self, self.paid_mana);
                self.trigger_ms = 0;
            } else if any_casting(w, self) {
                self.trigger_ms -= STEP_MS;
            }
        }
        // The event renderers only read, so they are skipped while nothing listens.
        if before > 0 && self.cooldown_ms == 0 && w.events.listening() {
            let slot = slot_value(w, self, holder, serial);
            let tick = w.tick();
            w.events.champion_cooldown_out(tick, slot);
        }
        if self.champion.is_some() && w.events.listening() {
            let slot = slot_value(w, self, holder, serial);
            let views = EventValue::List(views.iter().map(ChampionView::value).collect());
            let tick = w.tick();
            w.events.champion_stepped(tick, slot, elixir, views);
        }
        self.r#override = 0;
    }

    pub fn ability_paid(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, paid: EntityRef) {
        let Some(champion) = self.champion.clone() else {
            return;
        };
        match w.as_ch(paid) {
            Some(unit) if unit.entity.data.name == champion.name => {}
            _ => return,
        }
        compute(w, self);
        if self.champions.is_empty() {
            return;
        }
        let requested = self.champions.clone();
        for &copy in &requested {
            character_entity::request_ability(w, copy);
        }
        let ability = champion_ability_of(&self.champion);
        self.paid_mana = ability.mana_cost;
        if ability.refund_until_group_delivered {
            if ability.refund_until_delivered {
                crate::refuse!("{} sets both RefundUntilDelivered and RefundUntilGroupDelivered: no native", ability.name);
            }
            self.trigger_ms = 0;
            let mana = self.paid_mana;
            w.ch_mut(paid).carry_undelivered_cost(mana);
            w.ch_mut(paid).group_delivery_pending = true;
        } else if ability.refund_until_delivered {
            self.trigger_ms = 0;
            let mana = self.paid_mana;
            w.ch_mut(paid).carry_undelivered_cost(mana);
        } else {
            self.trigger_ms = ability.refund_window_ms;
        }
        self.cooldown_ms = self.cooldown_full_ms;
        if self.charges > 0 {
            self.charges -= 1;
        }
        let slot = slot_value(w, self, holder, serial);
        let ids: Vec<i32> = requested.iter().map(|&e| w.base_id(e)).collect();
        let tick = w.tick();
        w.events.champion_activated(tick, slot, &ids);
    }
}

fn any_casting(w: &BattleWorld, ctl: &ChampionController) -> bool {
    for &unit in &ctl.champions {
        let view = &w.ch(unit).entity.view;
        if (view.flags & view.flag_bits.casting_ability()) != 0
            || view.state == grid_entity_state::CASTING
        {
            return true;
        }
    }
    false
}

pub fn data_changed(w: &mut BattleWorld, ctl: &mut ChampionController, unit: EntityRef) {
    if ctl.champions.contains(&unit) {
        compute(w, ctl);
    }
}
