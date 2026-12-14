//! Shields, controllers, targeting in flight, resetable and ability areas, rectangle queries and champion hand-over.

use std::sync::Arc;

use super::BattleWorld;
use crate::battle::action::action_owner::name_of;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::buff_component;
use crate::battle::unit::buff_data::BuffData;
use crate::battle::unit::champion_controller;
use crate::battle::unit::character_entity::TARGETING_SLOT;
use crate::battle::unit::entity_filter_subject::EntityFilterSubject;
use crate::battle::unit::tower_entity::{self, champion_slot, champion_slot_mut};
use crate::battle::unit::world_entity::{self, thrown};
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state::ATTACKING;
use crate::battle::projectile::projectile_entity;

impl BattleWorld {
    pub fn shield_broken_caused(&mut self, broken: EntityRef, cause: Option<EntityRef>) {
        for entity in self.present.clone() {
            if let Some(c) = self.as_ch_mut(entity)
                && c.entity.data.attack_sequence.mode != 0
                && c.entity.base.is_active(TARGETING_SLOT)
                && c.entity.targeting.reference == Some(broken)
                && c.entity.view.state == ATTACKING
            {
                c.entity.targeting.clear_attack();
            }
        }
        world_entity::schedule_shield_lost(self, broken, cause);
    }

    pub fn shield_lost_scheduled_caused(&mut self, unit: EntityRef, action: &str, cause: Option<EntityRef>) {
        let in_pending_pass = self.holder.is_in_pending_pass();
        let (id, cause) = (self.base_id(unit), cause.map(|c| self.base_id(c)));
        self.events.shield_lost_scheduled(self.tick, id, action, cause, in_pending_pass);
    }

    pub fn followed_by_controller(&mut self, unit: EntityRef) -> bool {
        let side = self.we(unit).side();
        let Some(king) = self.king_tower(side) else {
            return false;
        };
        (1..=2).any(|n| champion_slot(self, king, n).is_some_and(|slot| champion_controller::follows(self, slot, unit)))
    }

    pub fn filter_buff(&mut self, area_effect: EntityRef, target: EntityRef, buff: &Arc<BuffData>, time: i32) {
        let (aid, tid) = (self.base_id(area_effect), self.base_id(target));
        self.events.area_buff(self.tick, aid, buff, time, &[tid]);
        let parent = if buff.controlled_by_parent { Some(area_effect) } else { None };
        let (level, side) = (self.aoe(area_effect).packed_level, self.aoe(area_effect).side);
        buff_component::apply_with_parent(self, target, buff.clone(), time, level, Some(area_effect), side, parent);
    }

    pub fn target_routing_in_flight(&mut self, projectile: EntityRef, unit: EntityRef) {
        for entity in self.holder.entities().to_vec() {
            if let Some(p) = self.as_proj(entity)
                && p.target == Some(unit)
                && !p.data.allow_reset_target
                && projectile_entity::registered_pending_amount(self, entity) != 0
            {
                crate::refuse!(
                    "{} lets {} go as it routes across with {} aimed at it, whose row keeps its target \
                     through the reset with damage on its way, not modelled",
                    self.proj(projectile).name(),
                    self.we(unit).name(),
                    self.proj(entity).name()
                );
            }
        }
        self.we_mut(unit).view.pending_damage_amount = 0;
        self.drop_projectiles_aimed_at(unit);
    }

    pub fn pathfind_entered(&mut self, unit: EntityRef) {
        self.drop_projectiles_aimed_at(unit);
    }

    pub fn drop_projectiles_aimed_at(&mut self, unit: EntityRef) {
        let mut dropped = Vec::new();
        for entity in self.holder.entities().to_vec() {
            if let Some(p) = self.as_proj_mut(entity)
                && p.target == Some(unit)
                && p.data.allow_reset_target
            {
                p.drop_target();
                dropped.push(p.name());
            }
        }
        if !dropped.is_empty() {
            let id = self.base_id(unit);
            self.events.projectiles_dropped(self.tick, id, &dropped);
        }
    }

    pub fn resetable_area_effect(&mut self, unit: EntityRef, row: &str, x: i32, y: i32) -> EntityRef {
        if self.ch(unit).clone {
            crate::refuse!("a clone makes {row}, whose clone byte nothing the battle models reads");
        }
        self.unit_area_effect(unit, row, x, y, "resetable")
    }

    /// The shared body of resetableAreaEffect and abilityAreaEffect: `createAreaEffect(row, x, y,
    /// side, level, null, how, unit.name(), unit, data.followsParent() ? unit : null)`.
    fn unit_area_effect(&mut self, unit: EntityRef, row: &str, x: i32, y: i32, how: &str) -> EntityRef {
        let data = thrown(self.records().area_effect(row));
        let e = self.we(unit);
        let (side, level, name) = (e.side(), e.packed_level, e.name().to_owned());
        let follow = if data.follows_parent { Some(unit) } else { None };
        self.create_area_effect_parented(row, x, y, side, level, None, how, &name, Some(unit), follow)
    }

    pub fn rectangle_query(
        &mut self,
        owner: EntityRef,
        x: i32,
        y: i32,
        half_width: i32,
        half_height: i32,
        filter: &GameObjectFilter,
    ) -> Vec<EntityRef> {
        let a = self.aoe(owner);
        let (side, name) = (a.side, a.data.name.clone());
        self.rectangle_query_side(side, &name, x, y, half_width, half_height, filter)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn rectangle_query_side(
        &mut self,
        side: i32,
        name: &str,
        x: i32,
        y: i32,
        half_width: i32,
        half_height: i32,
        filter: &GameObjectFilter,
    ) -> Vec<EntityRef> {
        let team = side & 1;
        let w: &BattleWorld = self;
        // entityOf(view) is the view's own ref.
        w.index.box_query(w, x, y, half_width, half_height, |v| {
            filter
                .matches(&EntityFilterSubject::new(w, world_entity::filter_subject(w, v)), team, name)
                .unwrap_or_else(|r| std::panic::panic_any(r))
        })
    }

    pub fn ability_area_effect(&mut self, unit: EntityRef, row: &str) -> EntityRef {
        let (x, y) = (self.we(unit).view.x, self.we(unit).view.y);
        self.unit_area_effect(unit, row, x, y, "ability")
    }

    pub fn hand_over_champion(&mut self, source: EntityRef, child: EntityRef) {
        let side = self.ch(child).entity.side();
        if let Some(king) = self.king_tower(side)
            && champion_slot(self, king, 1).is_some()
        {
            tower_entity::champion_spawned(self, king, child);
        }
        let (s, c) = (self.base_id(source), self.base_id(child));
        self.events.champion_handed_over(self.tick, s, c);
    }

    /// The side's king when its champion slots are made (`king != null && king.championSlot(1) != null`).
    fn king_with_slots(&mut self, side: i32) -> Option<EntityRef> {
        let king = self.king_tower(side)?;
        champion_slot(self, king, 1).map(|_| king)
    }

    pub fn followed_champion(&mut self, unit: EntityRef) -> bool {
        if self.ch(unit).clone {
            return false;
        }
        let Some(king) = self.king_with_slots(self.we(unit).side()) else {
            return false;
        };
        let (row, deploy_index) = (self.we(unit).data.name.clone(), self.ch(unit).deploy_index);
        (1..=2).any(|slot| {
            let controller = champion_slot(self, king, slot).expect("a made champion slot");
            controller.champion.as_ref().is_some_and(|f| f.name == row) && controller.deploy_index == deploy_index
        })
    }

    pub fn champion_cooldown_ms(&mut self, unit: EntityRef) -> i32 {
        let Some(king) = self.king_with_slots(self.we(unit).side()) else {
            return 0;
        };
        for n in 1..=2 {
            if let Some(slot) = champion_slot(self, king, n)
                && champion_controller::follows(self, slot, unit)
            {
                return slot.cooldown_ms;
            }
        }
        0
    }

    pub fn override_ability_button(&mut self, side: i32, action: ActionRef) {
        let Some(king) = self.king_with_slots(side) else {
            crate::refuse!("{} outside a match, which has no champion slots", name_of(self, action));
        };
        let tree = self.tree(action.tree);
        let Action::OverrideAbilityButtonState(row) = tree.get(tree.resolve(action.id)) else {
            unreachable!("overrideAbilityButton takes an OverrideAbilityButtonState");
        };
        let n = tower_entity::champion_slot_following(self, king, &row.champion);
        if n == 0 {
            return;
        }
        let slot = champion_slot_mut(self, king, n).expect("a made champion slot");
        if row.state != 0 {
            slot.set_override(row.state);
        }
        if row.reset_charges {
            slot.refill_charges();
        }
    }
}
