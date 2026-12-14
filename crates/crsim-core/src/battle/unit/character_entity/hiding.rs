//! Acceptance, hiding, resume, dash landing and riders.
//! `riders()` is the pub field `riders`.
//! split: hiding/dash_landing.rs holds dropReferenceOnHit, resume and landDash.

mod dash_landing;

pub use dash_landing::*;

use crate::battle::action::action_holder;
use crate::battle::battle_entity::KIND_PROJECTILE;
use crate::battle::data::client_17_456;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::entity_deaths;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::state::hide_handler;
use crate::pathfinding::target::reference_validator::TYPE_CHARACTER;

use super::CharacterEntity;

impl CharacterEntity {
    pub fn invisible(&self) -> bool {
        self.entity.buffs.invisible_count >= 1
    }

    fn tagged_hidden(&self) -> bool {
        let v = &self.entity.view;
        (v.flags & v.flag_bits.hidden()) != 0
    }

    fn ingame_pathfinding(&self) -> bool {
        self.entity.view.state == grid_entity_state::INGAME_PATHFIND
    }

    pub fn dodging_damage(&self) -> bool {
        self.entity.view.state == grid_entity_state::DASHING
            && self.entity.data.dash_immune_to_damage_time_ms > 0
            || self.timers().dash_immunity_remaining_ms >= 1
    }

    /// Dash-immune when this tick's visit began.
    pub fn dodged_at_visit(&self) -> bool {
        self.timers().dash_immunity_at_visit_ms >= 1
    }

    fn timers(&self) -> &crate::pathfinding::state::state_timers::StateTimers {
        &self.unit.as_ref().expect("a character's grid unit state").timers
    }
}

pub fn accepts(w: &BattleWorld, me: EntityRef, asker: Option<EntityRef>, area_query: bool) -> bool {
    let asker_type = asker.map(|a| w.grid(a).entity_type);
    accepts_typed(w, me, asker, asker_type, area_query)
}

/// `accepts` for a fresh asker view (ProjectileEntity.askerView): no entity is known behind it and
/// it is no area's own view, so only its type is read.
pub fn accepts_fresh(w: &BattleWorld, me: EntityRef, view: &GridEntity, area_query: bool) -> bool {
    accepts_typed(w, me, None, Some(view.entity_type), area_query)
}

/// `asker_type` is None for no asker; `asker` is the entity behind it, if any.
fn accepts_typed(
    w: &BattleWorld,
    me: EntityRef,
    asker: Option<EntityRef>,
    asker_type: Option<i32>,
    area_query: bool,
) -> bool {
    let c = w.ch(me);
    // Craft MDL: a tower targets a mounted rider (libg 0x12a8cc0); craft 20261204-210537: spell arrows hit it too.
    let asker_may = matches!(asker_type, Some(TYPE_CHARACTER | KIND_PROJECTILE));
    if c.parent.is_some() && !(c.entity.data.attached_can_take_damage && asker_may) {
        return false;
    }
    let character = asker_type == Some(TYPE_CHARACTER);
    if c.timers().spawn_immune && (asker_type.is_none() || character) {
        return false;
    }
    if c.invisible() {
        if character
            && !(area_query && c.entity.data.allow_area_damage_when_invisible)
            && !building_without_hit_points(w, asker)
        {
            return false;
        }
        return !hidden(w, me);
    }
    if asker.is_some_and(|a| w.reaches_hidden(a)) {
        return true;
    }
    !hidden(w, me)
}

fn building_without_hit_points(w: &BattleWorld, asker: Option<EntityRef>) -> bool {
    let Some(entity) = asker.and_then(|a| w.known.get(&a).copied()) else {
        return false;
    };
    let data = &w.we(entity).data;
    data.building && data.hitpoints == 0
}

pub fn hidden(w: &BattleWorld, me: EntityRef) -> bool {
    let c = w.ch(me);
    let data = &c.entity.data;
    c.waiting()
        || underground(w, me)
        || data.hides_when_not_attacking
            && hide_handler::hidden(c.timers().hide_counter_ms, data.hide_time_ms)
        || c.tagged_hidden()
}

pub fn underground(w: &BattleWorld, me: EntityRef) -> bool {
    let c = w.ch(me);
    tunnelling(w, me) || c.ingame_pathfinding() && !c.entity.data.ingame_pathfind_visible
}

pub fn tunnelling(w: &BattleWorld, me: EntityRef) -> bool {
    w.ch(me).entity.view.state == grid_entity_state::SPAWN_PATHFIND
}

pub fn reachable_while_hidden(w: &BattleWorld, me: EntityRef) -> bool {
    let c = w.ch(me);
    !tunnelling(w, me) && !c.ingame_pathfinding() && !c.tagged_hidden()
}

pub fn untouchable_dash(w: &BattleWorld, me: EntityRef, dash_immunity: bool) -> bool {
    let c = w.ch(me);
    tunnelling(w, me)
        || c.parent.is_some() && !c.entity.data.attached_can_take_damage
        || c.entity.view.state == grid_entity_state::DASHING
            && c.entity.data.dash_immune_to_damage_time_ms > 0
        || dash_immunity && c.timers().dash_immunity_remaining_ms >= 1
        || w.touchdown_scorer() == Some(me)
}

pub fn resume_after_drop(w: &mut BattleWorld, me: EntityRef) {
    resume(w, me);
}

pub fn attach_to(w: &mut BattleWorld, me: EntityRef, parent: EntityRef, angle: i32) {
    let c = w.ch_mut(me);
    c.parent = Some(parent);
    c.attach_angle = angle;
    w.ch_mut(parent).riders.push(me);
    w.ch_mut(me).entity.view.attached = true;
    super::unit_mut(w, me).timers.attached = true;
}

/// The riders' holders.
pub fn action_attached_children(w: &mut BattleWorld, me: EntityRef) -> Vec<EntityRef> {
    let c = w.ch(me);
    if !c.entity.data.spawn_attach || c.riders.is_empty() {
        return Vec::new();
    }
    let riders = c.riders.clone();
    let mut holders = Vec::with_capacity(riders.len());
    for rider in riders {
        if w.live_object(w.base_id(rider)) == Some(rider) {
            action_holder::holder_mut(w, rider);
            holders.push(rider);
        }
    }
    holders
}

pub fn parent_removed(w: &mut BattleWorld, me: EntityRef, removed: EntityRef) {
    let c = w.ch_mut(me);
    let Some(left) = c.parent.filter(|&p| p == removed) else {
        return;
    };
    c.parent = None;
    c.entity.view.attached = false;
    super::unit_mut(w, me).timers.attached = false;
    // Craft MDL: a rider that can take damage plays on, MOVING on its carrier's death tick.
    if w.ch(me).entity.data.attached_can_take_damage {
        super::set_state(w, me, grid_entity_state::MOVING);
        return;
    }
    // libg 0x12a78bc: a parent removed with a replacement (a morph) releases the rider without its vt+0x90 leaving.
    let replaced = w.ch(left).morphed && w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()));
    if !replaced {
        entity_deaths::parent_left(w, me, left);
    }
    w.ch_mut(me).released = true;
}

pub fn removal_requested(w: &BattleWorld, me: EntityRef) -> bool {
    let c = w.ch(me);
    c.released || c.morphed || c.destroyed_at_limit || c.timers().removal_requested
}

pub fn row_tags(w: &BattleWorld, me: EntityRef) -> i64 {
    w.ch(me).entity.data.game_tags_to_set
}
