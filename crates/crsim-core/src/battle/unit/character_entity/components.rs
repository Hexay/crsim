//! Elixir collector, spawner and the three components. The
//! inner component classes are the entity's slots (TARGETING_SLOT, HIT_POINTS_SLOT,
//! MOVEMENT_SLOT; their `index()` is the slot): the world's `BattleComponents` calls these fns.
//! The targeting visit's host is `TargetingHost` (character_entity.rs); the movement chain is
//! `with_movement_chain` (movement_chain.rs).

use crate::battle::data::client_17_456;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_component;
use crate::battle::unit::entity_deaths;
use crate::battle::unit::king_elixir;
use crate::battle::unit::unit_data::UnitData;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::r#move::attached_parent::AttachedParent;
use crate::pathfinding::r#move::movement_config::MovementConfig;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::r#move::movement_visit;
use crate::pathfinding::state::resume_helper;
use crate::pathfinding::target::targeting_config::TargetingConfig;
use crate::pathfinding::target::targeting_state::TargetingState;

use super::{CharacterEntity, MOVEMENT_SLOT, TargetingHost, unit_ref, with_movement_chain};

impl CharacterEntity {
    pub fn refresh_movement(&mut self) {
        let view = &mut self.entity.view;
        view.moved_since_copy = view.x != view.prev_x || view.y != view.prev_y;
    }
}

pub fn collect_elixir(w: &mut BattleWorld, me: EntityRef) {
    let data = w.ch(me).entity.data.clone();
    if data.mana_collect_amount <= 0 {
        return;
    }
    if w.ladder.is_none() {
        crate::refuse!(
            "{} collects elixir outside a match, where no king holds any",
            w.ch(me).entity.name()
        );
    }
    let period = data.mana_generate_time_ms;
    let rate = buff_component::spawn_rate(w, me);
    let c = w.ch_mut(me);
    c.collector_timer_ms += rate / 2;
    if c.collector_timer_ms < period {
        return;
    }
    let amount = data.mana_collect_amount;
    let side = c.entity.side();
    let ladder = w.ladder.as_mut().expect("a match");
    let max_mana = ladder.max_mana();
    if amount + ladder.side(side).whole_elixir() > max_mana {
        let c = w.ch_mut(me);
        c.collector_timer_ms = c.collector_timer_ms.min(period);
        return;
    }
    w.ch_mut(me).collector_timer_ms -= period;
    let ladder = w.ladder.as_mut().expect("a match");
    ladder.side_mut(side).add(amount * king_elixir::SCALE, max_mana);
    let id = w.base_id(me);
    w.events.elixir_collected(w.tick, id, side, amount);
}

pub fn spawner(w: &mut BattleWorld, me: EntityRef) {
    let data = w.ch(me).entity.data.clone();
    let interval = data.spawn_interval_ms;
    let pause = data.spawn_pause_time_ms;
    let limit = data.spawn_limit;
    let c = w.ch_mut(me);
    if limit >= 1 && c.spawns_left <= 0 && data.destroy_at_limit && !c.destroyed_at_limit {
        c.destroyed_at_limit = true;
        let id = w.base_id(me);
        w.events.destroyed_at_limit(w.tick, id);
    }
    let spawns_left = w.ch(me).spawns_left;
    let due = if spawns_left > 0 { interval + pause >= 1 } else { limit <= 0 && interval + pause > 0 };
    if data.spawn_character.is_none() || !due {
        return;
    }
    let view = &w.ch(me).entity.view;
    if (view.flags & view.flag_bits.no_summon()) == 0 {
        let rate = buff_component::spawn_rate(w, me);
        w.ch_mut(me).spawn_timer -= rate / 2;
    }
    if w.ch(me).spawn_timer > 0 {
        return;
    }
    let number = data.spawn_number;
    let count = if interval != 0 { 1 } else { number };
    let radius = if interval != 0 { 0 } else { data.spawn_radius };
    let row = spawn_row(w.ch(me), &data).unwrap_or_default();
    crate::battle::unit::character_spawns::live_spawn(w, me, &row, count, radius);
    let c = w.ch_mut(me);
    if limit >= 1 {
        c.spawns_left -= 1;
    }
    c.spawn_wave_made += count;
    let next = if c.spawn_wave_made < number {
        interval
    } else {
        c.spawn_wave_made = 0;
        let mut rows = 1 + i32::from(data.spawn_character2.is_some());
        rows += i32::from(data.spawn_character3.is_some());
        c.spawn_row_turn = (c.spawn_row_turn + 1) % rows;
        pause
    };
    c.spawn_timer = if c.spawn_timer + next > 1 { c.spawn_timer + next } else { 1 };
    let (timer, wave) = (c.spawn_timer, c.spawn_wave_made);
    let id = w.base_id(me);
    w.events.spawner_fired(w.tick, id, &row, count, radius, timer, wave);
}

fn spawn_row(entity: &CharacterEntity, data: &UnitData) -> Option<String> {
    match entity.spawn_row_turn {
        1 => data.spawn_character2.clone(),
        2 => data.spawn_character3.clone(),
        _ => data.spawn_character.clone(),
    }
}

pub fn visit_targeting(w: &mut BattleWorld, me: EntityRef) {
    if w.ch(me).deploying() || w.ch(me).waiting() {
        return;
    }
    if let Some(parent) = w.ch(me).parent {
        let view = &w.we(parent).view;
        if (view.flags & view.flag_bits.no_attack()) != 0 {
            crate::refuse!(
                "{} rides on a parent that may not attack, whose hold on its hit no run holds",
                w.ch(me).entity.name()
            );
        }
    }
    let leads_away = unit_ref(w, me).movement.route_leads_away != 0;
    let c = w.ch_mut(me);
    c.entity.targeting.route_leads_away = leads_away;
    c.entity.selection.begin_tick();
    let loading = c.entity.targeting.special_load_pending;
    let movement_on = c.entity.base.is_active(MOVEMENT_SLOT);
    // Gotcha: the visit works on a copy of the movement; the slot's stays the canonical one
    // (TargetingHost keeps them in step around every call that reaches battle code).
    let mut movement = movement_on.then(|| unit_ref(w, me).movement.clone());
    let mut t = std::mem::replace(
        &mut w.ch_mut(me).entity.targeting,
        TargetingState::new(EntityRef(u32::MAX), TargetingConfig::default()),
    );
    let mut selection = std::mem::replace(
        &mut w.ch_mut(me).entity.selection,
        crate::pathfinding::target::selection_chain::SelectionChain::new(0),
    );
    let index = w.index.share();
    let synced = movement.as_ref().map(|m| m.dash_time_ms);
    {
        let mut host = TargetingHost::new(w, me, movement.is_some(), synced);
        selection.visit(&mut t, me, movement.as_mut(), &index, &mut host);
        host.finish(movement.as_ref());
    }
    let c = w.ch_mut(me);
    c.entity.targeting = t;
    c.entity.selection = selection;
    if !loading && w.ch(me).entity.targeting.special_load_pending {
        super::special_armed(w, me);
    }
    if w.ch(me).entity.selection.outcome.resume_requested {
        let config = unit_ref(w, me).state_config.clone();
        let queries = w.ch_mut(me).state_queries();
        super::with_setter(w, me, None, None, |w, setter, host| {
            let mut bound = setter.with_host(host);
            resume_helper::resume(w, me, &config, &queries, &mut Vec::new(), &mut bound);
        });
    }
}

pub fn visit_hit_points(w: &mut BattleWorld, me: EntityRef) {
    w.hits.empty_queued_total(me);
    let c = w.ch_mut(me);
    let hp = c.entity.hit_points.as_ref().expect("a hit-points component's hit points");
    if hp.shield >= 1 {
        let view = &mut c.entity.view;
        view.pending_flags |= view.flag_bits.has_shield();
    }
    let state = c.entity.view.state;
    let hp = c.entity.hit_points.as_ref().expect("a hit-points component's hit points");
    if hp.hit_points < 1
        || state == states::DEPLOYING
        || state == states::WAITING_TO_DEPLOY
        || state == states::SPAWN_PATHFIND
    {
        return;
    }
    let before = hp.hit_points;
    if c.entity.decay() {
        entity_deaths::decay_death(w, me, before);
    }
}

pub fn visit_movement(w: &mut BattleWorld, me: EntityRef) {
    w.ch_mut(me).speed_budget = 0;
    if !w.ch(me).entity.view.movement_active {
        return;
    }
    let mut component = std::mem::replace(&mut super::unit_mut(w, me).movement, MovementState::new());
    if let Some(parent) = w.ch(me).parent {
        let data = w.ch(me).entity.data.clone();
        let attached = AttachedParent { entity: parent, share_angle: w.ch(me).attach_angle };
        let config = MovementConfig::for_rider(
            data.spawn_angle_shift,
            data.spawn_max_angle,
            data.spawn_attach_max_rotation,
            data.flying_height,
        );
        let parent_config = MovementConfig::for_parent(w.ch(parent).entity.data.spawn_radius);
        with_movement_chain(w, me, &mut component, |w, component, queries, chain| {
            movement_visit::movement_visit(
                component, w, me, Some(&attached), &config, Some(&parent_config), queries, false,
                chain,
            );
        });
        super::unit_mut(w, me).movement = component;
        return;
    }
    let config = unit_ref(w, me).movement_config.clone();
    // libg 0x12febb4: a push in flight skips the neighbours and the water test under NO_CHECKCOLLISIONS.
    let view = &w.ch(me).entity.view;
    let unchecked = client_17_456::plays(w.records().tables().version())
        && (view.flags & view.flag_bits.no_check_collisions()) != 0;
    let (budget, relocations) =
        with_movement_chain(w, me, &mut component, |w, component, queries, chain| {
            movement_visit::movement_visit(
                component, w, me, None, &config, None, queries, unchecked, chain,
            );
            (queries.last_speed_budget(), queries.relocations().to_vec())
        });
    let full = component.charge_progress >= MovementState::CHARGE_COMPLETE;
    super::unit_mut(w, me).movement = component;
    w.ch_mut(me).speed_budget = budget;
    let id = w.base_id(me);
    for r in &relocations {
        w.events.relocated(w.tick, id, r[0], r[1], r[2], r[3]);
    }
    if w.ch(me).charged && !full {
        w.events.charge_lost(w.tick, id);
    }
    w.ch_mut(me).charged = full;
}
