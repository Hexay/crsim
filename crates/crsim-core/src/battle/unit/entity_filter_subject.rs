//! A WorldEntity as a game object filter asks about it: a short-lived host over the world.

use std::collections::BTreeSet;

use crsim_tables::Refusal;

use crate::battle::filter::filter_subject::{CHARACTER, FilterSubject};
use crate::pathfinding::grid_entities::EntityRef;

use super::battle_world::BattleWorld;
use super::buff_instance;
use super::world_entity::{self, WorldEntity};

#[derive(Clone, Copy)]
pub struct EntityFilterSubject<'a> {
    pub world: &'a BattleWorld,
    pub entity: EntityRef,
}

impl<'a> EntityFilterSubject<'a> {
    pub fn new(world: &'a BattleWorld, entity: EntityRef) -> Self {
        EntityFilterSubject { world, entity }
    }

    fn we(&self) -> &'a WorldEntity {
        self.world.world_entity(self.entity).expect("a filter subject is a WorldEntity")
    }
}

impl FilterSubject for EntityFilterSubject<'_> {
    fn object_type(&self) -> i32 {
        CHARACTER
    }

    fn team(&self) -> i32 {
        self.we().side() & 1
    }

    fn tags(&self) -> i64 {
        self.we().view.flags
    }

    fn crown_tower(&self) -> bool {
        self.we().view.crown_tower
    }

    fn building(&self) -> bool {
        self.we().data.building
    }

    fn alive(&self) -> bool {
        self.we().view.alive
    }

    fn hidden(&self) -> bool {
        world_entity::hidden(self.world, self.entity)
    }

    fn underground(&self) -> bool {
        world_entity::underground(self.world, self.entity)
    }

    fn summoner(&self) -> bool {
        self.we().data.king
    }

    fn flying(&self) -> bool {
        world_entity::layer_air(self.world, self.entity)
    }

    fn has_hit_points(&self) -> bool {
        self.we().hit_points.is_some()
    }

    fn princess_tower(&self) -> bool {
        self.we().data.summoner_tower
    }

    fn is_clone(&self) -> bool {
        self.world.as_ch(self.entity).is_some_and(|c| c.clone)
    }

    fn attached_child(&self) -> bool {
        self.world
            .as_ch(self.entity)
            .is_some_and(|c| c.parent.is_some() && !c.entity.data.attached_can_take_damage)
    }

    fn row_name(&self) -> &str {
        &self.we().data.name
    }

    fn row_global_id(&self) -> Result<i32, Refusal> {
        Ok(self.we().data.global_id)
    }

    fn state(&self) -> i32 {
        self.we().view.state
    }

    fn dash_immune_ms(&self) -> i32 {
        self.we().data.dash_immune_to_damage_time_ms
    }

    fn dash_immunity_left_ms(&self) -> i32 {
        self.world.as_ch(self.entity).map_or(0, |c| {
            c.unit.as_ref().expect("a character carries its unit").timers.dash_immunity_remaining_ms
        })
    }

    fn invisible_counter(&self) -> i32 {
        self.we().buffs.invisible_count
    }

    fn ignores_pushback(&self) -> bool {
        self.we().data.ignore_pushback || self.we().buffs.ignores_push_back()
    }

    fn kamikaze(&self) -> bool {
        self.we().data.kamikaze
    }

    fn ignores_resurrect(&self) -> bool {
        self.we().data.ignore_resurrect
    }

    fn buffed_by(&self, rows: &BTreeSet<String>, applier_id: i32) -> bool {
        for instance in &self.we().buffs.items {
            if rows.contains(&instance.buff.name) && buff_instance::applied_by(self.world, instance, applier_id) {
                return true;
            }
        }
        false
    }
}
