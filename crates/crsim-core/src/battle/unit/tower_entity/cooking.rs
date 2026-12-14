//! The king's anonymous CookingHost (`cookingHost()` refuses a
//! non-king; each host method is a `cooking_*` fn the CookingHost module dispatches to).

use std::sync::Arc;

use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::projectile::projectile_entity::ProjectileEntity;
use crate::battle::projectile::projectile_launcher;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::world_entity::WorldEntity;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::r#move::movement_state::MovementState;

use super::TARGETING_SLOT;

/// Its refusal of a tower that is no king.
pub fn cooking_host(w: &BattleWorld, me: EntityRef) -> EntityRef {
    if !w.tower(me).data().king {
        crate::refuse!("{} cooks, which only a king tower is modelled to do", w.we(me).name());
    }
    me
}

pub fn cooking_towers(w: &BattleWorld, me: EntityRef) -> Vec<i32> {
    let side = w.tower(me).side();
    let mut ids = Vec::new();
    for tower in w.princess_towers(side) {
        // Gotcha: princess_towers is by team; in 2v2 a Chef cooks only at its own seat's tower.
        if w.tower(tower).side() == side {
            ids.push(w.base_id(tower));
        }
    }
    ids
}

pub fn cooking_attacking(w: &BattleWorld, _me: EntityRef, tower_id: i32) -> bool {
    entity(w, tower_id).view.state == states::ATTACKING
}

pub fn cooking_scaled(w: &BattleWorld, _me: EntityRef, tower_id: i32, contribution: i32) -> i32 {
    entity(w, tower_id).buffs.hit_speed(contribution)
}

pub fn cooking_candidates(w: &mut BattleWorld, me: EntityRef, filter: &GameObjectFilter) -> Vec<i32> {
    let team = w.tower(me).side() & 1;
    let name = w.tower(me).data().name.clone();
    let mut ids = Vec::new();
    for entity in w.filtered_entities(filter, team, &name) {
        ids.push(w.base_id(entity));
    }
    ids
}

pub fn cooking_found(w: &BattleWorld, _me: EntityRef, id: i32) -> bool {
    w.live_object(id).is_some()
}

pub fn cooking_state(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    entity(w, id).view.state
}

pub fn cooking_has_hit_points(w: &BattleWorld, _me: EntityRef, id: i32) -> bool {
    entity(w, id).hit_points.is_some()
}

fn hit_points(w: &BattleWorld, id: i32) -> &crate::pathfinding::combat::hit_points::HitPoints {
    entity(w, id).hit_points.as_ref().expect("an entity with hit points")
}

pub fn cooking_maximum(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    let hp = hit_points(w, id);
    hp.maximum + hp.shield_maximum
}

pub fn cooking_current(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    let hp = hit_points(w, id);
    hp.hit_points + hp.shield
}

pub fn cooking_scaled_threshold(w: &BattleWorld, _me: EntityRef, id: i32, base: i32) -> i32 {
    let entity = entity(w, id);
    level_scaling::scale(
        &ScalingGlobals::standard(),
        base,
        entity.packed_level,
        ScalingMode::CardHitpoints,
        Some(&entity.data.rarity),
    )
}

pub fn cooking_buff_count(w: &BattleWorld, _me: EntityRef, id: i32, buff: &str) -> i32 {
    let mut count = 0;
    for instance in &entity(w, id).buffs.items {
        if instance.buff.name == buff {
            count += 1;
        }
    }
    count
}

pub fn cooking_squared_distance(w: &BattleWorld, _me: EntityRef, tower_id: i32, id: i32) -> i32 {
    let tower = &entity(w, tower_id).view;
    let other = &entity(w, id).view;
    fixed_math::squared_distance(tower.x, tower.y, other.x, other.y)
}

pub fn cooking_throw_allowed(
    w: &BattleWorld,
    _me: EntityRef,
    tower_id: i32,
    wait_after_attack_ms: i32,
    threshold_ms: i32,
) -> bool {
    let tower = entity(w, tower_id);
    if !tower.base.is_active(TARGETING_SLOT) || tower.view.state != states::ATTACKING {
        return true;
    }
    let row = &tower.data;
    if row.load_time_ms - tower.targeting.load_timer_ms <= wait_after_attack_ms {
        return false;
    }
    let hit_speed = row.hit_speed_ms;
    let attack_time = tower.targeting.attack_timer_ms;
    hit_speed - (attack_time - attack_time / hit_speed * hit_speed) > threshold_ms
}

pub fn cooking_turn(w: &mut BattleWorld, _me: EntityRef, tower_id: i32, id: i32) {
    let (tx, ty) = {
        let tower = &entity(w, tower_id).view;
        (tower.x, tower.y)
    };
    let other = &entity(w, id).view;
    let mut facing = [other.x - tx, other.y - ty];
    fixed_math::normalize(&mut facing, MovementState::DIRECTION_SCALE);
    let tower = live(w, tower_id);
    let view = &mut w.we_mut(tower).view;
    view.dir_x = facing[0];
    view.dir_y = facing[1];
}

pub fn cooking_throw_at(
    w: &mut BattleWorld,
    me: EntityRef,
    data: &Arc<ProjectileData>,
    tower_id: i32,
    target_id: i32,
    start_offset: i32,
) {
    let side = w.tower(me).side();
    let projectile = ProjectileEntity::new(w, data, side);
    let projectile = w.push(Slot::Projectile(Box::new(projectile)));
    let (tower_x, tower_y) = {
        let tower = &entity(w, tower_id).view;
        (tower.x, tower.y)
    };
    let target = live(w, target_id);
    let mut dx = w.we(target).view.x - tower_x;
    let mut dy = w.we(target).view.y - tower_y;
    let length = fixed_math::isqrt(dx * dx + dy * dy);
    if length != 0 {
        dx = fixed_math::div(start_offset * dx, length);
        dy = fixed_math::div(dy * start_offset, length);
    }
    let king = &w.we(me).view;
    let sz = king.z + king.height_offset;
    projectile_launcher::launch_thrown(w, projectile, me, target, tower_x + dx, tower_y + dy, sz);
    w.launch(projectile);
}

fn entity(w: &BattleWorld, id: i32) -> &WorldEntity {
    w.we(live(w, id))
}

fn live(w: &BattleWorld, id: i32) -> EntityRef {
    w.live_object(id).unwrap_or_else(|| panic!("no live object {id}"))
}
