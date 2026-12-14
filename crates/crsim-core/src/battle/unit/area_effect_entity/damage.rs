//! An area effect's hit, and its anonymous `AreaDamage.Queries`.

use std::cell::RefCell;

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity;
use crate::battle::unit::hit_queue;
use crate::battle::unit::world_entity;
use crate::battle::unit::world_events::values;
use crate::pathfinding::combat::area_damage::{self, Area, Queries};
use crate::pathfinding::combat::damage_result::DamageResult;
use crate::pathfinding::grid_entities::EntityRef;

use super::gate::{AreaEffectValidatorQueries, Asked, flush};

pub fn hit(w: &mut BattleWorld, me: EntityRef, radius: i32, damage: i32) {
    w.aoe_mut(me).asking = Some("area_damage");
    let a = w.aoe(me);
    let data = a.data.clone();
    let (x, y) = (a.x, a.y);
    let owner = a.owner.clone();
    let tower = ((data.crown_tower_damage_percent.max(-100) + 100) * damage + 99) / 100;
    let mut area = Area::new(
        x,
        y,
        radius,
        damage,
        tower,
        0,
        data.maximum_targets,
        !data.only_enemies,
        data.hits_air,
        data.hits_ground,
        data.shared_damage,
    );
    area.push = data.pushback;
    area.push_x = x;
    area.push_y = y;
    let entities = w.present();
    let validator = AreaEffectValidatorQueries::snapshot(w, me);
    let mut queries = AreaHitQueries { me, affects_hidden: data.affects_hidden, asked: &validator.asked };
    let outcome = area_damage::damage(w,&owner, &entities, &area, &validator, &mut queries);
    flush(w, me, &validator.asked);
    let rendered = values::outcome(w, &outcome);
    let (tick, id) = (w.tick(), w.base_id(me));
    w.events.area_effect_damaged(tick, id, &area, rendered);
}

/// The anonymous `AreaDamage.Queries` of `hit`. The validator's held calls are told before the
/// first hit, in the order validation asks them.
struct AreaHitQueries<'v> {
    me: EntityRef,
    affects_hidden: bool,
    asked: &'v RefCell<Vec<Asked>>,
}

impl Queries<BattleWorld> for AreaHitQueries<'_> {
    fn untouchable(&self, w: &BattleWorld, victim: EntityRef) -> bool {
        world_entity::passed_by(w, victim, self.affects_hidden)
    }

    fn damage(&mut self, w: &mut BattleWorld, victim: EntityRef, amount: i32, _hit_id: i32) -> DamageResult {
        flush(w, self.me, self.asked);
        hit_queue::deal_area_effect_damage(w, self.me, Some(victim), amount)
    }

    fn push(&mut self, w: &mut BattleWorld, victim: EntityRef, x: i32, y: i32, distance: i32) -> bool {
        flush(w, self.me, self.asked);
        w.as_ch(victim).is_some() && character_entity::pushed_by_area_damage(w, victim, x, y, distance)
    }
}
