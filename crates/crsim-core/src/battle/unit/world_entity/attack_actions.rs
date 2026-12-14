//! Hit counting, the hit and attack actions, the drain's buff,
//! the step's pushback and damage, and the ping-pong returns.

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::data::client_17_456;
use crate::battle::projectile::projectile_amounts;
use crate::battle::unit::attack_sequence::Entry;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_component;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::target::targeting_state::TargetingState;

use super::{GATED_SLOT, WorldEntity, action_holder, build_action, entry_action_row, hold};

impl WorldEntity {
    pub(crate) fn attack_action_name(&self) -> Option<String> {
        let sequence = &self.data.attack_sequence;
        let index = self.targeting.attack_sequence_index;
        if index != TargetingState::NO_SEQUENCE_STEP
            && (index as usize) < sequence.order.len()
            && !sequence.entries.is_empty()
            && let Some(custom) = &sequence.entry_at(index).custom_on_attack_action
        {
            return Some(custom.clone());
        }
        self.data.on_attack_action.clone()
    }

    pub fn buff_on_damage_at_drain(&self) -> Option<String> {
        let sequence = &self.data.attack_sequence;
        if sequence.replaces_attack()
            && let Some(custom) = &sequence.entry_at(self.targeting.attack_sequence_index).custom_buff_on_damage
        {
            return Some(custom.clone());
        }
        self.data.buff_on_damage.clone()
    }

    pub fn buff_on_damage_time_at_drain(&self) -> i32 {
        let sequence = &self.data.attack_sequence;
        if sequence.replaces_attack() {
            let custom = sequence
                .entry_at(self.targeting.attack_sequence_index)
                .custom_buff_on_damage_time;
            if custom >= 0 {
                return custom;
            }
        }
        self.data.buff_on_damage_time_ms
    }

    pub fn step_melee_pushback(&self) -> i32 {
        let sequence = &self.data.attack_sequence;
        if !sequence.replaces_attack() {
            return 0;
        }
        sequence.entry_at(self.targeting.attack_sequence_index).melee_pushback
    }

    pub fn step_melee_pushback_all(&self) -> bool {
        let sequence = &self.data.attack_sequence;
        if !sequence.replaces_attack() {
            return false;
        }
        sequence.entry_at(self.targeting.attack_sequence_index).melee_pushback_all
    }

    pub fn attack_damage(&self) -> i32 {
        let sequence = &self.data.attack_sequence;
        if !sequence.replaces_attack() {
            return self.damage;
        }
        let entry = sequence.entry_at(self.targeting.attack_sequence_index);
        if entry.damage == Entry::ROW_DAMAGE {
            return self.damage;
        }
        let globals = ScalingGlobals::standard();
        let packed = self.packed_level;
        let amount = entry
            .projectile
            .clone()
            .map(|p| move || projectile_amounts::damage(&globals, &p, packed));
        level_scaling::damage(
            &globals,
            entry.damage,
            packed,
            Some(&self.data.rarity),
            self.data.king,
            self.data.summoner_tower,
            amount.as_ref().map(|f| f as &dyn Fn() -> i32),
        )
    }
}

pub fn count_hit(w: &mut BattleWorld, me: EntityRef, target: EntityRef, buff_held: bool) {
    let old = w.we(me).hit_counter;
    w.we_mut(me).hit_counter = old + 1;
    if w.we(me).buffs.removes_on_attack() {
        if !buff_held {
            crate::refuse!(
                "{} hits {} carrying a buff removed on attack, by a typed hit or damage over time, which is not modelled",
                w.we(me).name(),
                w.we(target).name()
            );
        }
        buff_component::remove_on_attack(w, me);
    }
    run_hit_target_action(w, me, target, buff_held);
    let data = w.we(me).data.clone();
    let counts = &data.buff_after_hits_counts;
    if counts.is_empty() {
        return;
    }
    if !buff_held {
        crate::refuse!(
            "{} hits {} with BuffAfterHits [{}] by a typed hit or damage over time, which is not modelled",
            w.we(me).name(),
            w.we(target).name(),
            data.buff_after_hits.join(", ")
        );
    }
    if data.buff_after_hits.len() != counts.len() || data.buff_after_hits_times_ms.len() != counts.len() {
        crate::refuse!(
            "{} lists BuffAfterHits, counts and times of different lengths, not modelled",
            w.we(me).name()
        );
    }
    let mut buff: Option<&str> = None;
    let mut time = 0;
    for (i, &count) in counts.iter().enumerate() {
        if count <= old {
            continue;
        }
        if count > w.we(me).hit_counter {
            break;
        }
        buff = Some(&data.buff_after_hits[i]);
        time = data.buff_after_hits_times_ms[i];
        if i == counts.len() - 1 {
            w.we_mut(me).hit_counter = 0;
        }
    }
    let (tick, id, target_id) = (w.tick(), w.base_id(me), w.base_id(target));
    let after = w.we(me).hit_counter;
    w.events.hit_counted(tick, id, target_id, old, after, buff, time);
    if let Some(buff) = buff {
        let buff = w.buff_data(buff);
        let (level, side) = (w.we(me).packed_level, w.we(me).side());
        buff_component::apply(w, me, buff, time, level, Some(me), side);
    }
}

fn run_hit_target_action(w: &mut BattleWorld, me: EntityRef, target: EntityRef, held: bool) {
    let Some(name) = w.we(me).data.on_hit_target_action.clone() else {
        return;
    };
    if !held {
        crate::refuse!(
            "{} hits {} with OnHitTargetAction {name} by a typed hit or damage over time, which is not modelled",
            w.we(me).name(),
            w.we(target).name()
        );
    }
    let row = match w.we(me).hit_target_action_row {
        Some(row) => row,
        None => {
            let row = build_action(w, me, &name);
            w.we_mut(me).hit_target_action_row = Some(row);
            row
        }
    };
    let holder = action_holder(w, me);
    let instigator = action_holder(w, target);
    action_holder::schedule_caused(w, holder, row, OWN_DELAY, false, Some(instigator));
}

pub fn run_attack_action(w: &mut BattleWorld, me: EntityRef, target: Option<EntityRef>) {
    let action = w.we(me).attack_action_name();
    let (Some(action), Some(target)) = (action, target) else {
        return;
    };
    let cause = w.entity_of(target);
    let row = if Some(&action) == w.we(me).data.on_attack_action.as_ref() {
        match w.we(me).attack_action_row {
            Some(row) => row,
            None => {
                let row = build_action(w, me, &action);
                w.we_mut(me).attack_action_row = Some(row);
                row
            }
        }
    } else {
        entry_action_row(w, me, &action)
    };
    let holder = action_holder(w, me);
    let instigator = action_holder(w, cause);
    action_holder::schedule_caused(w, holder, row, OWN_DELAY, false, Some(instigator));
}

/// The step's additional action for a special (charged) or normal hit, run on the attacker as
/// its OnAttackAction is.
pub fn run_additional_attack_action(w: &mut BattleWorld, me: EntityRef, target: Option<EntityRef>, special: bool) {
    let e = w.we(me);
    let sequence = &e.data.attack_sequence;
    if !sequence.replaces_attack() {
        return;
    }
    let entry = sequence.entry_at(e.targeting.attack_sequence_index);
    let name = if special {
        entry.additional_on_special_attack_action.clone()
    } else {
        entry.additional_on_normal_attack_action.clone()
    };
    let Some(name) = name else {
        return;
    };
    let row = entry_action_row(w, me, &name);
    let holder = action_holder(w, me);
    let instigator = target.map(|t| {
        let cause = w.entity_of(t);
        action_holder(w, cause)
    });
    action_holder::schedule_caused(w, holder, row, OWN_DELAY, false, instigator);
}

pub fn run_attack_self_action(w: &mut BattleWorld, me: EntityRef) {
    let Some(name) = w.we(me).data.on_attack_self_action.clone() else {
        return;
    };
    let row = match w.we(me).attack_self_action_row {
        Some(row) => row,
        None => {
            let row = build_action(w, me, &name);
            w.we_mut(me).attack_self_action_row = Some(row);
            row
        }
    };
    let holder = action_holder(w, me);
    let mark = action_holder::holder(w, holder).map_or(0, |h| h.pending.len());
    action_holder::schedule_caused(w, holder, row, OWN_DELAY, false, Some(holder));
    // 17.456 (craft MDQ): it runs ahead of the OnStartingAttackAction the same wrap queued, so
    // Hunter_2026_choose_attack sees the ambush consumed; at once breaks Valkyrie_crazy_3 (craft MDB).
    let starting = w.as_ch(me).and_then(|c| c.starting_attack_row);
    if let Some(starting) = starting
        && client_17_456::plays(w.records().tables().version())
    {
        action_holder::queue_ahead_of(w, holder, mark, starting);
    }
}

/// 17.456 holds the last launch and lets a return go only while targeting is on.
pub fn pingpong_returned(w: &mut BattleWorld, me: EntityRef, projectile: EntityRef) {
    let native = client_17_456::plays(w.records().tables().version());
    if !w.we(me).base.is_active(GATED_SLOT) {
        if !native {
            hold(w, me, projectile);
        }
        return;
    }
    let e = w.we_mut(me);
    if native {
        e.held = None;
    }
    e.targeting.visit_suspended = false;
}

pub fn pingpong_deflected(w: &mut BattleWorld, me: EntityRef, _projectile: EntityRef) {
    let e = w.we_mut(me);
    e.held = None;
    e.targeting.visit_suspended = false;
}
