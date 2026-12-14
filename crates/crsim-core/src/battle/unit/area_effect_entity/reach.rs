//! An area effect's age, the removal hook, the spawner, the hit actions, the buff test, the
//! radius and the hit. Split: pull.rs holds the launch, its chooser and the pull; damage.rs the hit's AreaDamage host.

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_spawns;
use crate::battle::unit::world_entity;
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state::WAITING_TO_DEPLOY;
use crate::pathfinding::index::spatial_index::SpatialIndex;
use crate::pathfinding::index::spatial_query::SpatialQuery;

use super::{AreaEffectEntity, CHARACTER_TYPE_MASK, accepts};

pub fn action_team(w: &BattleWorld, me: EntityRef) -> i32 {
    SpatialIndex::team(w, me)
}

pub fn alive_timer_fired(w: &mut BattleWorld, me: EntityRef, action: &str) {
    let (tick, id) = (w.tick(), w.base_id(me));
    w.events.alive_timer_fired(tick, id, action);
}

pub fn spawn(w: &mut BattleWorld, me: EntityRef, before: i32, after: i32, radius: i32) {
    let a = w.aoe(me);
    let delay = a.data.spawn_initial_delay_ms;
    let interval = a.data.spawn_interval_ms;
    let top = a.data.spawn_max_count;
    let mut done = 0.max((before - delay) / interval);
    let mut due = 0.max((after - delay) / interval);
    if top > 0 {
        done = top.min(done);
        due = top.min(due);
    }
    let mut total = (a.lifetime() - delay) / interval;
    if top != 0 {
        total = top.min(total);
    }
    if total < 1 {
        return;
    }
    let shuffled = a.data.spawn_randomize_sequence;
    if shuffled && w.aoe(me).spawn_order.is_none() {
        let order = character_spawns::spawn_order(w, me, total);
        w.aoe_mut(me).spawn_order = Some(order);
    }
    for _ in 0..due - done {
        let angle = if shuffled {
            let order = w.aoe(me).spawn_order.as_ref().expect("a spawn order");
            order[(done % total) as usize] * 360 / total
        } else {
            unshuffled_angle(w, me, done, total)
        };
        character_spawns::area_spawn(w, me, angle, radius);
    }
}

/// libg 0x129f7d8 without SpawnRandomizeSequence: SpawnAngleShift less the step, turned to face
/// forward (team 0 at 360, any other team at 180); no draw.
fn unshuffled_angle(w: &BattleWorld, me: EntityRef, done: i32, total: i32) -> i32 {
    let forward = if action_team(w, me) == 0 { 360 } else { 180 };
    w.aoe(me).data.spawn_angle_shift - done * 360 / total + forward
}

pub fn on_hit_actions(w: &mut BattleWorld, me: EntityRef, radius: i32, hits: i32) {
    w.aoe_mut(me).asking = Some("on_hit_action");
    let a = w.aoe(me);
    let data = a.data.clone();
    let (x, y, side) = (a.x, a.y, a.side);
    let query = SpatialQuery::new(x, y, radius, 0, false, true, CHARACTER_TYPE_MASK, -1);
    let Some(views) = w.index.query(&*w, query) else {
        return;
    };
    let mut found = Vec::new();
    for &view in &views {
        found.push(w.entity_of(view));
    }
    let row = data.on_hit_action.clone().expect("an on-hit action");
    for _ in 0..hits {
        for &target in &found {
            let t = w.we(target);
            if !HitPoints::alive_of(t.hit_points.as_ref()) {
                continue;
            }
            if data.ignore_buildings && t.view.building {
                continue;
            }
            if !data.affects_hidden && world_entity::hidden(w, target) {
                continue;
            }
            let t = w.we(target);
            let same_team = (t.side() & 1) == (side & 1);
            if if same_team { data.only_enemies } else { data.only_own_troops } {
                continue;
            }
            let air = t.view.air;
            if !data.hits_air && air || !data.hits_ground && !air {
                continue;
            }
            if world_entity::untouchable_dash(w, target, true) {
                continue;
            }
            let target_id = w.base_id(target);
            if data.one_hit_per_target && w.aoe(me).reached.contains(&target_id) {
                continue;
            }
            if !on_hit_filter(w, me, target) {
                continue;
            }
            super::hits::schedule_on_hit(w, me, target, &row, true);
            if data.one_hit_per_target {
                w.aoe_mut(me).reached.push(target_id);
            }
        }
    }
    w.index.release(Some(&views));
}

pub fn on_hit_filter(w: &mut BattleWorld, me: EntityRef, target: EntityRef) -> bool {
    let data = w.aoe(me).data.clone();
    let t = w.we(target);
    if t.view.building && data.ignore_buildings {
        return false;
    }
    let flags = t.view.flags;
    let bits = t.view.flag_bits;
    if (flags & bits.untargetable()) != 0 || data.cloning && (flags & bits.no_clone()) != 0 {
        return false;
    }
    if data.cloning
        && (t.data.ignore_clone
            || w.as_ch(target).is_some_and(|c| c.clone)
            || !HitPoints::alive_of(t.hit_points.as_ref()))
    {
        return false;
    }
    if !data.cloning && world_entity::untouchable_dash(w, target, true) {
        return false;
    }
    accepts(w, me, target)
}

pub fn buff_reaches(w: &mut BattleWorld, me: EntityRef, target: EntityRef) -> bool {
    w.aoe_mut(me).asking = Some("area_buff");
    let a = w.aoe(me);
    let data = a.data.clone();
    let side = a.side;
    let t = w.we(target);
    let same_team = ((side & 1) == 0) == ((t.side() & 1) == 0);
    if !same_team && data.only_own_troops {
        return false;
    }
    if same_team && data.only_enemies {
        return false;
    }
    if !HitPoints::alive_of(t.hit_points.as_ref()) {
        return false;
    }
    if world_entity::passed_by(w, target, data.affects_hidden) || world_entity::untouchable(w, target) {
        return false;
    }
    let t = w.we(target);
    if t.view.state == WAITING_TO_DEPLOY {
        return false;
    }
    if t.data.building && data.ignore_buildings {
        return false;
    }
    if (t.view.flags & t.view.flag_bits.untargetable()) != 0 {
        return false;
    }
    accepts(w, me, target)
}

pub fn hit(w: &mut BattleWorld, me: EntityRef, radius: i32, damage: i32) {
    super::damage::hit(w, me, radius, damage);
}

impl AreaEffectEntity {
    /// `AliveTimer.Age`: `lifetime() - countdown`.
    pub fn alive_age(&self) -> i32 {
        self.lifetime() - self.countdown
    }

    pub fn entity_removed(&mut self, removed: EntityRef) {
        if self.parent == Some(removed) {
            self.parent = None;
            if self.data.link_to_instigator_life {
                self.end();
            }
        }
        if self.follow == Some(removed) {
            if !self.data.stay_after_parent_dies {
                self.end();
            }
            self.follow = None;
        }
    }

    pub fn struck_list_holds(&self, id: i32) -> bool {
        self.struck.contains(&id)
    }

    pub fn reached_list_holds(&self, id: i32) -> bool {
        self.reached.contains(&id)
    }

    pub fn age(&self) -> i32 {
        self.lifetime() - self.countdown
    }

    pub fn deflect_radius(&self) -> i32 {
        if self.data.deflects_projectiles { self.radius_now(self.lifetime()) } else { 0 }
    }

    pub fn radius_now(&self, life: i32) -> i32 {
        let big = self.data.max_radius;
        let small = self.data.radius;
        if big == 0 || life == 0 {
            return small;
        }
        let t = big - self.countdown * (big - small) / life;
        if t > small { t.min(big) } else { small }
    }

    pub fn is_removable(&self) -> bool {
        self.countdown < 0
    }
}
