//! The expression environment's answers `call` delegates to.

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::unit::battle_validator_queries;
use crate::battle::unit::character_entity;
use crate::battle::unit::tower_entity;
use crate::battle::unit::world_entity;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::combat::rarity_table::RarityTable;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::target::reference_validator::TYPE_CHARACTER;

use super::*;

impl BattleExpressionEnvironment<'_> {
    pub fn has_crown_tower_in_range(&mut self, range: i32) -> i32 {
        let me = self.world.we(self.context);
        if me.view.entity_type != TYPE_CHARACTER {
            crate::refuse!(
                "has_crown_tower_in_range on {}, which is not a character, is not modelled",
                me.name()
            );
        }
        let side = me.side();
        if side == NEUTRAL_SIDE {
            crate::refuse!(
                "has_crown_tower_in_range on {} of the neutral side, not established",
                me.name()
            );
        }
        let other_side = (side & 1) ^ 1;
        let reach = i64::from(range) + i64::from(me.data.collision_radius);
        for tower in self.world.princess_towers(other_side) {
            if self.within_reach(tower, reach) {
                return 1;
            }
        }
        let Some(king) = self.world.king_tower(other_side) else {
            crate::refuse!(
                "has_crown_tower_in_range on {} with no king on the other side",
                self.world.we(self.context).name()
            );
        };
        i32::from(self.within_reach(king, reach))
    }

    pub fn within_reach(&self, tower: EntityRef, reach: i64) -> bool {
        let tower = &self.world.we(tower).view;
        let me = &self.world.we(self.context).view;
        let dx = i64::from(tower.x - me.x);
        let dy = i64::from(tower.y - me.y);
        let limit = i64::from(tower.collision_radius) + reach;
        dx * dx + dy * dy <= limit * limit
    }

    pub fn valid_position(&self, x: i32, y: i32) -> i32 {
        let map = self.world.tile_map;
        if (x | y) < 0 || x >= map.width() * CELL_UNITS || y >= map.height() * CELL_UNITS {
            return 0;
        }
        i32::from(!map.is_water(x / CELL_UNITS, y / CELL_UNITS))
    }

    /// `followingSlot()` answers the slot's number here; the controller is the king's slot.
    pub fn ability_charges_left(&mut self) -> i32 {
        let Some(character) = self.world.as_ch(self.context) else {
            return NO_CHARGES;
        };
        if !character.entity.data.ability.as_ref().is_some_and(|a| a.max_charges >= 1) {
            return NO_CHARGES;
        }
        let slot = character_entity::following_slot(self.world, self.context);
        if slot == 0 {
            return NO_CHARGES;
        }
        let side = self.world.we(self.context).side();
        let king = self.world.king_tower(side).expect("a followed slot has a king");
        tower_entity::champion_slot(self.world, king, slot).map_or(NO_CHARGES, |c| c.charges)
    }

    pub fn attack_count(&mut self) -> i32 {
        let me = self.world.we(self.context);
        let attack_time = me.targeting.attack_timer_ms;
        let hit_speed = me.data.hit_speed_ms;
        let count = if hit_speed < 1 { 0 } else { attack_time / hit_speed };
        let tick = self.world.tick();
        let id = self.world.base_id(self.context);
        self.world.events.attack_count_read(tick, id, attack_time, count);
        count
    }

    pub fn target_hp(&self) -> i32 {
        let Some(target) = self.world.we(self.context).targeting.reference else {
            return 0;
        };
        let entity = self.world.we(self.reference_entity(target, "target_hp"));
        match &entity.hit_points {
            Some(hp) if entity.base.is_active(HIT_POINTS_SLOT) => hp.hit_points,
            _ => 0,
        }
    }

    pub fn enough_to_kill_target(&mut self, amount: i32) -> i32 {
        let me = self.world.we(self.context);
        let target = me.targeting.reference;
        let Some(target) = target.filter(|_| me.base.is_active(0)) else {
            return 0;
        };
        let entity = self.reference_entity(target, "is_enough_to_kill_target");
        let e = self.world.we(entity);
        if e.hit_points.is_none() || !e.base.is_active(HIT_POINTS_SLOT) {
            return 0;
        }
        i32::from(battle_validator_queries::lethal(self.world, entity, amount))
    }

    /// 17.456 `scale(base, percent)`: the percent of the base, unleveled; Miner_crazy_3's
    /// ActionTakeDamage levels it (craft MEE: 194, 243). Truncation is not separated (76's 25% steps divide).
    pub fn scaled(&self, base: i32, percent: i32) -> i32 {
        base * percent / 100
    }

    pub fn damage(&self) -> i32 {
        let Some(character) = self.world.as_ch(self.context) else {
            crate::refuse!(
                "damage on {}, which is not a character, is not modelled",
                self.world.we(self.context).name()
            );
        };
        if character.entity.targeting.special_load_pending {
            crate::refuse!(
                "damage on {} with a special attack loading, not modelled",
                character.entity.name()
            );
        }
        character.entity.attack_damage()
    }

    pub fn direction_offset(&self, length: i32, along_width: bool) -> i32 {
        let Some(character) = self.world.as_ch(self.context) else {
            crate::refuse!(
                "direction_offset on {}, which is not a character, is not modelled",
                self.world.we(self.context).name()
            );
        };
        let mut facing = [character.entity.view.dir_x, character.entity.view.dir_y];
        fixed_math::normalize(&mut facing, length);
        if along_width { facing[0] } else { facing[1] }
    }

    /// Gotcha: the entity lookup is read as `known` (a plain map get): the world's `entity_of`
    /// never answers none and takes `&mut`.
    pub fn reference_entity(&self, target: EntityRef, function: &str) -> EntityRef {
        let Some(&entity) = self.world.known.get(&target) else {
            crate::refuse!(
                "{function} on {}'s reference, which has left the battle",
                self.world.we(self.context).name()
            );
        };
        entity
    }

    pub fn target_max_hp(&self, arguments: &[i32]) -> i32 {
        let me = self.world.we(self.context);
        let Some(target) = me.targeting.reference.filter(|_| me.base.is_active(0)) else {
            return 0;
        };
        let Some(&entity) = self.world.known.get(&target) else {
            crate::refuse!("target_max_hp on {}'s reference, which has left the battle", me.name());
        };
        if self.world.as_ch(entity).is_none() {
            crate::refuse!(
                "target_max_hp on {}, which is not a character, is not modelled",
                self.world.we(entity).name()
            );
        }
        let entity = self.world.we(entity);
        let Some(hit_points) = entity.hit_points.as_ref().filter(|_| entity.base.is_active(HIT_POINTS_SLOT))
        else {
            return 0;
        };
        if arguments.is_empty() {
            return hit_points.maximum * GROWTH_PERCENT / 100;
        }
        let row = &entity.data;
        let packed = packed_level::pack(
            (RarityTable::COMMON.relative_level << 8) | (arguments[0] & 0xff),
            &row.rarity,
        );
        level_scaling::hitpoints(
            &ScalingGlobals::standard(),
            row.hitpoints,
            packed,
            Some(&row.rarity),
            false,
            false,
        )
    }

    pub fn as_int(&mut self, arguments: &[i32]) -> i32 {
        let action_context = self.action_context("as_int");
        if let Some(value) = self.world.context(action_context).read(arguments[0]) {
            return value;
        }
        if arguments.len() == 2 { arguments[1] } else { AS_INT_NO_DEFAULT }
    }

    /// 17.456 (libg 0x129b968 case 0x36, 0x155f900): whether the list under key holds the global id.
    pub fn list_contains(&mut self, arguments: &[i32]) -> i32 {
        let action_context = self.action_context("list_contains");
        let listed = self.world.context(action_context).list(arguments[0]);
        i32::from(listed.iter().any(|&e| self.world.base_id(e) == arguments[1]))
    }

    /// `&mut`: `actionHolder()` makes the holder on first use.
    fn action_context(&mut self, function: &str) -> ContextRef {
        let mut action_context = action_holder::holder_mut(self.world, self.context).current;
        if action_context.is_none() {
            action_context = action_holder::active_context(self.world);
        }
        let Some(action_context) = action_context else {
            crate::refuse!(
                "{function} on {} with no action context, which is not established",
                self.world.we(self.context).name()
            );
        };
        action_context
    }

    pub fn target_is_ground(&self) -> i32 {
        let me = self.world.we(self.context);
        let Some(target) = me.targeting.reference.filter(|_| me.base.is_active(0)) else {
            return 0;
        };
        let Some(&entity) = self.world.known.get(&target) else {
            crate::refuse!("target_is_ground on {}'s reference, which has left the battle", me.name());
        };
        i32::from(world_entity::layer_ground(self.world, entity))
    }
}
