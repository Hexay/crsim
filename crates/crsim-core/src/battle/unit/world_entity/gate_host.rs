//! The combat gate (split from damage_queries.rs).

use super::*;

pub fn combat_gate(
    w: &mut BattleWorld,
    me: EntityRef,
    targeting_on: bool,
    mut route_preparer: impl FnMut(&mut BattleWorld),
) {
    let e = w.we(me);
    let before = e.targeting.reference;
    let alive = HitPoints::alive_of(e.hit_points.as_ref());
    let hit_speed = e.buffs.hit_speed(combat_gate::HIT_SPEED_STEP_MS);
    let row_has_hit_points = e.data.hitpoints != 0;
    let keep_current_target = keeps_target_while_casting(w, me);
    let on = combat_gate::targeting_on(
        w,
        me,
        targeting_on,
        alive,
        hit_speed,
        row_has_hit_points,
        keep_current_target,
        &mut route_preparer,
    );
    if let Some(before) = before
        && w.we(me).targeting.reference.is_none()
    {
        let (entity, reference) = (w.base_id(me), w.base_id(before));
        w.events.combat_gate_dropped(w.tick, entity, reference, hit_speed);
    }
    let stunned = alive && hit_speed == 0;
    let e = w.we(me);
    if on != e.base.is_active(GATED_SLOT) && (stunned || e.gate_stunned) {
        let entity = w.base_id(me);
        w.events.combat_component_switched(w.tick, entity, on, hit_speed);
    }
    let e = w.we_mut(me);
    e.gate_stunned = stunned;
    e.base.set_active(GATED_SLOT, on);
    if !on {
        e.view.pending_flags |= e.view.flag_bits.combat_disabled();
        targeting_switched_off(w, me);
    }
}
