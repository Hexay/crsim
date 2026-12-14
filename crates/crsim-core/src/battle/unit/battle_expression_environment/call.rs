//! The expression environment's `call`, the answer to each function id.

use crate::battle::expression::battle_functions;
use crate::battle::unit::character_entity;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entity_state;

use super::*;

impl BattleExpressionEnvironment<'_> {
    pub fn call_function(&mut self, id: i32, arguments: &[i32]) -> i32 {
        let context = self.context;
        if id == AS_INT {
            return self.as_int(arguments);
        }
        if id == SELF {
            return self.world.base_id(context);
        }
        if id == LIST_CONTAINS {
            return self.list_contains(arguments);
        }
        if id >= DATA_ROW_BASE {
            // The call id carries the answer (see `resolve`).
            return id - DATA_ROW_BASE;
        }
        if id >= VARIABLE_BASE {
            return world_entity::variable(self.world, context, id - VARIABLE_BASE);
        }
        if id >= GAME_TAG_BASE {
            let mask = self.world.game_tag_masks[(id - GAME_TAG_BASE) as usize];
            return i32::from((mask & !self.world.we(context).view.flags) == 0);
        }
        if id == X {
            return self.world.we(context).view.x;
        }
        if id == Y {
            return self.world.we(context).view.y;
        }
        if id == KING_TOWER_DAMAGED {
            let side = self.world.we(context).side();
            let king = self.world.king_tower(side);
            return i32::from(king.is_some_and(|king| {
                self.world
                    .we(king)
                    .hit_points
                    .as_ref()
                    .is_some_and(|hp| hp.hit_points < hp.maximum)
            }));
        }
        if id == TOWER_DESTROYED {
            let side = self.world.we(context).side();
            if self.world.team_vs_team() {
                return self.team_tower_destroyed(side);
            }
            return i32::from(self.world.princess_tower_count(side) < PRINCESS_TOWERS_KEPT);
        }
        if id == COOP_KING_TOWER_DAMAGED || id == COOP_TOWER_DESTROYED {
            if !self.world.team_vs_team() {
                return 0;
            }
            let side = self.world.we(context).side();
            if id == COOP_TOWER_DESTROYED {
                return self.team_tower_destroyed(partner_side(side));
            }
            return self.pool_damaged(side);
        }
        if id == TEAM_INDEX {
            let side = self.world.we(context).side();
            return if side == NEUTRAL_SIDE { NEUTRAL_TEAM } else { side & 1 };
        }
        if id == TEAM_Y_DIRECTION {
            return if arguments[0] == 0 { -1 } else { 1 };
        }
        if id == MAP_WIDTH {
            return self.world.tile_map.width() * CELL_UNITS;
        }
        if id == MAP_HEIGHT {
            return self.world.tile_map.height() * CELL_UNITS;
        }
        if id == HP || id == MAX_HP {
            let entity = self.world.we(context);
            let Some(hit_points) = entity.hit_points.as_ref() else {
                crate::refuse!(
                    "{} on {}, which has no hit points",
                    battle_functions::by_id(id).name,
                    entity.name()
                );
            };
            if id == HP {
                return hit_points.hit_points;
            }
            if !arguments.is_empty() {
                crate::refuse!("max_hp with a level, a lookup of the row at that level, is not modelled");
            }
            return hit_points.maximum * GROWTH_PERCENT / 100;
        }
        if id == TARGET_MAX_HP {
            return self.target_max_hp(arguments);
        }
        if id == TARGET_IN_RANGE {
            let me = self.world.we(context);
            let Some(target) = me.targeting.reference else {
                return 0;
            };
            let other = &self.world.we(target).view;
            let dx = i64::from(other.x - me.view.x);
            let dy = i64::from(other.y - me.view.y);
            let reach =
                i64::from(other.collision_radius) + i64::from(arguments[0]) + i64::from(me.view.collision_radius);
            return i32::from(dx * dx + dy * dy <= reach * reach);
        }
        if id == TARGET_IS_GROUND {
            return self.target_is_ground();
        }
        if id == ATTACK_COUNT {
            return self.attack_count();
        }
        if id == HIT_TIMER {
            return self.world.we(context).targeting.attack_timer_ms;
        }
        if id == RAND {
            return self.world.random.next(arguments[0], "BattleExpressionEnvironment.call:382");
        }
        if id == HAS_DATA {
            return i32::from(arguments[0] == self.world.we(context).data.global_id);
        }
        if id == GET_RADIUS {
            return self.world.we(context).data.collision_radius;
        }
        if id == IS_CLONE {
            let Some(character) = self.world.as_ch(context) else {
                crate::refuse!(
                    "is_clone on {}, which is not a character, is not modelled",
                    self.world.we(context).name()
                );
            };
            return i32::from(character.clone);
        }
        self.call_late(id, arguments)
    }

    /// The rest of `call`, split off for length.
    fn call_late(&mut self, id: i32, arguments: &[i32]) -> i32 {
        let context = self.context;
        if id == IS_COMBAT_ENABLED {
            return i32::from(self.world.we(context).base.is_active(0));
        }
        if id == IS_MOVING {
            return if self.world.as_ch(context).is_some() {
                character_entity::moving_answer(self.world, context)
            } else {
                0
            };
        }
        if id == IS_KAMIKAZING {
            let Some(character) = self.world.as_ch(context) else {
                crate::refuse!(
                    "is_kamikazing on {}, which is not a character, is not modelled",
                    self.world.we(context).name()
                );
            };
            return i32::from(character.kamikaze_hit_ended);
        }
        if id == IS_ACTIVE_OR_SECONDARY_CHAMPION || id == IS_CHAMPION {
            return i32::from(self.world.as_ch(context).is_some() && self.world.followed_champion(context));
        }
        if id == IS_DEPLOYING {
            return i32::from(
                self.world
                    .as_ch(context)
                    .is_some_and(|c| c.entity.view.state == grid_entity_state::DEPLOYING),
            );
        }
        if id == ABILITY_CHARGES_LEFT {
            return self.ability_charges_left();
        }
        if id == IS_VALID_POSITION {
            return self.valid_position(arguments[0], arguments[1]);
        }
        if id == IS_DODGING_DAMAGE {
            return i32::from(self.world.as_ch(context).is_some_and(|c| c.dodging_damage()));
        }
        if id == HAS_CROWN_TOWER_IN_RANGE {
            return self.has_crown_tower_in_range(arguments[0]);
        }
        // 17.456 (native 072446: BrokenCannon_crazy_3's on-hit damage); towers count, their rows set IsBuilding.
        if id == IS_BUILDING {
            return i32::from(self.world.we(context).data.building);
        }
        if id == IS_CROWN_TOWER {
            return i32::from(self.world.we(context).target_view.crown_tower_target);
        }
        if id == CHARACTER_LEVEL {
            let packed = self.world.we(context).packed_level;
            return i32::from(packed as i8) + ((packed >> 8) & LEVEL_STEPS_MASK);
        }
        if id == TARGET_HP {
            return self.target_hp();
        }
        if id == IS_ENOUGH_TO_KILL_TARGET {
            return self.enough_to_kill_target(arguments[0]);
        }
        if id == DAMAGE {
            return self.damage();
        }
        if id == SCALE {
            return self.scaled(arguments[0], arguments[1]);
        }
        if id == DIRECTION_OFFSET_X || id == DIRECTION_OFFSET_Y {
            return self.direction_offset(arguments[0], id == DIRECTION_OFFSET_X);
        }
        // libg 0x129b968 case 0x2d / 0x12abac0: 0 unless chained, else the members from the chain's head.
        if id == GROUP_COUNT {
            let Some(character) = self.world.as_ch(context) else {
                crate::refuse!(
                    "group_count on {}, which is not a character, is not modelled",
                    self.world.we(context).name()
                );
            };
            if !character.chained {
                return 0;
            }
            let mut head = context;
            while let Some(previous) = self.world.ch(head).chain_previous {
                head = previous;
            }
            let mut count = 0;
            let mut member = Some(head);
            while let Some(m) = member {
                count += 1;
                member = self.world.ch(m).chain_next;
            }
            return count;
        }
        if id == IS_NPC_BATTLE {
            // Gotcha: 0 in an NPC battle too, unestablished; its one reader picks between inert effects.
            return 0;
        }
        crate::refuse!("the battle does not answer {} yet", battle_functions::by_id(id).name)
    }

    // Native-derived: 2v2 king activation.
    /// 2v2 `tower_destroyed()`: the player's one princess tower is down. Gotcha: 1v1's count
    /// against PRINCESS_TOWERS_KEPT would wake every 2v2 king at tick 0 (123411 tick 577: side 3's
    /// king ignores a Mini P.E.K.K.A. in range).
    fn team_tower_destroyed(&self, side: i32) -> i32 {
        i32::from(self.world.princess_tower_count(side) < PLAYER_PRINCESS_TOWERS)
    }

    // Native-derived: 2v2 king activation.
    /// 2v2 `coop_king_tower_damaged()`: the team's pool, held by its primary king, is damaged.
    /// Gotcha: a pool hit wakes the partner king too (20261128-194047: pool hit at tick 295 with
    /// both princesses up, partner king 5000004 attacking at 691).
    fn pool_damaged(&mut self, side: i32) -> i32 {
        let king = self.world.king_tower(world_entity::team(side));
        i32::from(king.is_some_and(|king| {
            self.world.we(king).hit_points.as_ref().is_some_and(|hp| hp.hit_points < hp.maximum)
        }))
    }
}

/// Each 2v2 player spawns one princess tower (`King_PrincessTowers2v2`).
const PLAYER_PRINCESS_TOWERS: i32 = 1;

/// A 2v2 player's teammate: sides 0/2 and 1/3 (123411 tick 734: side 3's princess falls, side 1's
/// king fires from 818 while its own princess stands).
fn partner_side(side: i32) -> i32 {
    side ^ 2
}
