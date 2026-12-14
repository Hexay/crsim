//! A death's damage and a dash landing's area, both a pushing area
//! around their owner.

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity;
use crate::battle::unit::unit_data::UnitData;
use crate::battle::unit::world_entity;
use crate::battle::unit::world_events::values;
use crate::pathfinding::combat::area_damage::{self, Area, Queries};
use crate::pathfinding::combat::damage_result::DamageResult;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::target::validator_queries::StandardValidatorQueries;

use super::DEATH_DAMAGE_LIMIT;

pub fn death_damage(w: &mut BattleWorld, dying: EntityRef, data: &UnitData) {
    let radius = data.death_damage_radius;
    let push = data.death_push_back;
    let damage = level_scaling::scale(
        &ScalingGlobals::standard(),
        data.death_damage,
        w.we(dying).packed_level,
        ScalingMode::CardDamage,
        Some(&data.rarity),
    );
    if radius < 1 || (damage < 1 && push < 1) {
        return;
    }
    let tower_damage = ((data.crown_tower_damage_percent.max(-100) + 100) * damage + 99) / 100;
    pushing_area(w, dying, radius, damage, tower_damage, 0, push, false);
}

pub fn dash_landing_area(w: &mut BattleWorld, dasher: EntityRef, damage: i32, hit_id: i32) {
    let (radius, push) = {
        let data = &w.we(dasher).data;
        (data.dash_radius, data.dash_push_back)
    };
    pushing_area(w, dasher, radius, damage, damage, hit_id, push, true);
}

/// The owner's targeting is copied out for the area (the area only reads it).
#[allow(clippy::too_many_arguments)]
pub fn pushing_area(
    w: &mut BattleWorld,
    owner: EntityRef,
    radius: i32,
    damage: i32,
    tower_damage: i32,
    hit_id: i32,
    push: i32,
    gated: bool,
) {
    let me = w.we(owner);
    let (x, y) = (me.view.x, me.view.y);
    let air = me.data.attacks_air;
    let ground = !air || me.data.attacks_ground;
    let mut area = Area::new(x, y, radius, damage, tower_damage, hit_id, DEATH_DAMAGE_LIMIT, false, air, ground, false);
    area.push = push;
    area.push_x = x;
    area.push_y = y;
    let targeting = me.targeting.clone();
    let entities = w.present.clone();
    let mut queries = PushingAreaQueries { owner, gated };
    let outcome = area_damage::damage(w, &targeting, &entities, &area, &StandardValidatorQueries, &mut queries);
    let (tick, id) = (w.tick(), w.base_id(owner));
    let rendered = values::outcome(w, &outcome);
    w.events.area_damaged(tick, id, &area, rendered);
}

pub struct PushingAreaQueries {
    pub owner: EntityRef,
    pub gated: bool,
}

/// The world's handle for `victim`; a victim the area found is in the battle.
fn entity_of(w: &BattleWorld, victim: EntityRef) -> EntityRef {
    *w.known.get(&victim).expect("an area's victim is in the battle")
}

impl Queries<BattleWorld> for PushingAreaQueries {
    fn untouchable(&self, w: &BattleWorld, victim: EntityRef) -> bool {
        let entity = entity_of(w, victim);
        if self.gated {
            world_entity::passed_by_area_collection(w, entity)
        } else {
            world_entity::passed_by(w, entity, false)
        }
    }

    fn damage(&mut self, w: &mut BattleWorld, victim: EntityRef, dealt: i32, id: i32) -> DamageResult {
        let entity = entity_of(w, victim);
        w.hits.deal_area_damage(self.owner, entity, dealt, id)
    }

    fn push(&mut self, w: &mut BattleWorld, victim: EntityRef, from_x: i32, from_y: i32, distance: i32) -> bool {
        let entity = entity_of(w, victim);
        w.as_ch(entity).is_some() && character_entity::pushed_by_area_damage(w, entity, from_x, from_y, distance)
    }
}
