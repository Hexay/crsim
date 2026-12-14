//! Turning, the LumberjackGhostWait, GhostEvo and Counter
//! hosts (`lumberjack_ghost_*`, `ghost_*`, `counter_target`) and the summon's reference.

use crate::battle::action::action_holder;
use crate::battle::action::action_owner::name_of;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::action::counter::CounterColumns;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::entity_filter_subject::EntityFilterSubject;
use crate::battle::unit::world_entity::{combat_gate, filter_subject, layer_air};
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::target::reference_validator;

use super::{
    COUNTER_SCALE_STEP_MS, FACING_LENGTH, TARGETING_SLOT, prepare_route, selection_validate,
    set_reference_plain,
};

pub fn turn_toward(w: &mut BattleWorld, me: EntityRef, reference: Option<EntityRef>) {
    let Some(reference) = reference else {
        let running: Vec<ActionRef> = action_holder::holder_mut(w, me).running.iter().map(|i| i.action).collect();
        for action in running {
            if matches!(w.tree(action.tree).get(action.id), Action::TargetIndicatorAttack(_)) {
                crate::refuse!(
                    "{} turns toward no reference with a target indicator attack, not modelled",
                    w.ch(me).entity.name()
                );
            }
        }
        return;
    };
    let (rx, ry) = {
        let view = &w.we(reference).view;
        (view.x, view.y)
    };
    let view = &mut w.ch_mut(me).entity.view;
    let mut vector = [rx - view.x, ry - view.y];
    fixed_math::normalize(&mut vector, FACING_LENGTH);
    view.dir_x = vector[0];
    view.dir_y = vector[1];
}

pub fn lumberjack_ghost_name(w: &BattleWorld, me: EntityRef) -> String {
    w.ch(me).entity.name().to_owned()
}

pub fn lumberjack_ghost_row_sets_no_damage(w: &BattleWorld, me: EntityRef) -> bool {
    let e = &w.ch(me).entity;
    (e.data.game_tags_to_set & e.view.flag_bits.no_damage()) != 0
}

pub fn lumberjack_ghost_renew_spawn_immunity(w: &mut BattleWorld, me: EntityRef) {
    w.ch_mut(me).start_spawn_immunity();
}

pub fn lumberjack_ghost_first_remaining_ms(w: &BattleWorld, me: EntityRef, buff: &str) -> i32 {
    for instance in &w.ch(me).entity.buffs.items {
        if instance.buff.name == buff {
            return instance.remaining;
        }
    }
    -1
}

pub fn lumberjack_ghost_carries(w: &BattleWorld, me: EntityRef, buff: &str) -> bool {
    w.ch(me).entity.buffs.carries(buff)
}

/// Its refusal of a clone.
pub fn ghost_evo_host(w: &BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    if w.ch(me).clone {
        crate::refuse!(
            "{} is a clone running {}, which is not modelled",
            w.ch(me).entity.name(),
            name_of(w, action)
        );
    }
    me
}

/// `action` is the host's.
pub fn ghost_started(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) {
    let tick = w.tick();
    let id = w.base_id(me);
    let name = name_of(w, action);
    w.events.ghost_evo_started(tick, id, &name, phase);
}

pub fn ghost_invisible(w: &BattleWorld, me: EntityRef) -> bool {
    w.ch(me).entity.buffs.invisible_count > 0
}

pub fn ghost_reference(w: &BattleWorld, me: EntityRef) -> Option<EntityRef> {
    w.ch(me).entity.targeting.reference
}

pub fn ghost_x_of(w: &BattleWorld, _me: EntityRef, entity: EntityRef) -> i32 {
    w.we(entity).view.x
}

pub fn ghost_y_of(w: &BattleWorld, _me: EntityRef, entity: EntityRef) -> i32 {
    w.we(entity).view.y
}

pub fn ghost_x(w: &BattleWorld, me: EntityRef) -> i32 {
    w.ch(me).entity.view.x
}

pub fn ghost_y(w: &BattleWorld, me: EntityRef) -> i32 {
    w.ch(me).entity.view.y
}

/// The made area effect (its holder is itself).
pub fn ghost_make_area(
    w: &mut BattleWorld,
    me: EntityRef,
    row: &str,
    x: i32,
    y: i32,
    target: Option<EntityRef>,
) -> EntityRef {
    w.ghost_area(me, row, x, y, target)
}

pub fn ghost_summoned(
    w: &mut BattleWorld,
    me: EntityRef,
    reference: Option<EntityRef>,
    x: i32,
    y: i32,
    countdown_ms: i32,
) {
    let tick = w.tick();
    let id = w.base_id(me);
    // GhostEvo refuses a summon without a reference before it asks this.
    let reference = w.base_id(reference.expect("the summon's reference"));
    w.events.ghost_summoned(tick, id, reference, x, y, countdown_ms);
}

pub fn take_summon_reference(w: &mut BattleWorld, me: EntityRef, reference: Option<EntityRef>) {
    let Some(reference) = reference else {
        return;
    };
    if !HitPoints::alive_of(w.we(reference).hit_points.as_ref()) {
        return;
    }
    if !selection_validate(w, me, Some(reference), reference_validator::MODE_TAKE) {
        return;
    }
    set_reference_plain(w, me, Some(reference));
}

pub fn summon_reveal(w: &mut BattleWorld, me: EntityRef) {
    let e = &w.ch(me).entity;
    let state = e.view.state;
    let on = e.base.is_active(TARGETING_SLOT)
        && state != grid_entity_state::DEPLOYING
        && state != grid_entity_state::WAITING_TO_DEPLOY;
    combat_gate(w, me, on, |w| prepare_route(w, me));
}

/// The counter-target callback, over the columns and the spawn host; the holder the instigator action runs on.
pub fn counter_target(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    columns: &CounterColumns,
    source: Option<EntityRef>,
) -> Option<EntityRef> {
    let attacker = source.filter(|&s| w.as_we(s).is_some())?;
    let (side, name) = {
        let e = &w.ch(me).entity;
        (e.side(), e.name().to_owned())
    };
    let included = columns.included_filter.as_ref();
    let matched = included.is_some_and(|f| {
        f.matches(&EntityFilterSubject::new(w, filter_subject(w, attacker)), side & 1, &name)
            .unwrap_or_else(|r| std::panic::panic_any(r))
    });
    if !matched {
        if !columns.counter_flying && layer_air(w, attacker) {
            return None;
        }
        if w.we(attacker).data.range > columns.attacker_range_threshold {
            return None;
        }
    }
    {
        let e = &w.ch(me).entity;
        if (e.view.flags & e.view.flag_bits.no_attack()) != 0 {
            return None;
        }
        if !e.base.is_active(TARGETING_SLOT)
            && !(e.view.state == grid_entity_state::DEPLOYING && columns.deploy_active)
        {
            return None;
        }
        if e.buffs.hit_speed(COUNTER_SCALE_STEP_MS) < 1 {
            return None;
        }
    }
    // 17.456 lands no BuffOnDamage on a countered hit (craft RR2); the older client is unread.
    if w.we(attacker).data.may_buff_on_damage() && w.hits.countered_hit_drops_buff {
        w.hits.countered = Some(attacker);
    } else if w.we(attacker).data.may_buff_on_damage() {
        crate::refuse!(
            "{} counters a hit of {}, whose BuffOnDamage on a countered hit is not modelled",
            name_of(w, action),
            w.we(attacker).name()
        );
    }
    let e = &mut w.ch_mut(me).entity;
    e.targeting.clear_attack();
    e.view.pending_flags |= e.view.flag_bits.no_pushback();
    action_holder::holder_mut(w, attacker);
    Some(attacker)
}
