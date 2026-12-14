//! What LadderMatch asks of the world, answered from the slots; the drain is HitQueue.drain's.

use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::failure::Built;
use crate::battle::entity_holder;
use crate::battle::r#match::ladder_match::{ClearedKind, LadderMatch, LadderWorld};
use crate::battle::unit::{character_entity, hit_queue};
use crate::pathfinding::grid_entities::EntityRef;

use super::{BattleWorld, Slot};

impl BattleWorld {
    /// Whether the match is Touchdown (libg isTouchdown 0xfff7f8).
    pub fn touchdown_mode(&self) -> bool {
        self.ladder.as_ref().and_then(LadderMatch::touchdown).is_some()
    }

    /// Whether a Touchdown match holds the field frozen (after a touchdown, until its referee runs).
    pub fn touchdown_frozen(&self) -> bool {
        self.ladder.as_ref().and_then(LadderMatch::touchdown).is_some_and(|t| t.is_frozen())
    }

    /// The unit that scored the current touchdown: immune to damage like a dashing one (libg 0x12a72c4's last term).
    pub fn touchdown_scorer(&self) -> Option<EntityRef> {
        self.ladder.as_ref().and_then(LadderMatch::touchdown).and_then(|t| t.scorer())
    }
}

impl LadderWorld for BattleWorld {
    fn ladder(&self) -> &LadderMatch {
        self.ladder.as_ref().expect("a Ladder match is running")
    }

    fn ladder_mut(&mut self) -> &mut LadderMatch {
        self.ladder.as_mut().expect("a Ladder match is running")
    }

    fn records(&self) -> &BattleRecords {
        BattleWorld::records(self)
    }

    fn live(&self) -> Vec<EntityRef> {
        self.holder.entities().to_vec()
    }

    fn entity_id(&self, entity: EntityRef) -> i32 {
        self.base_id(entity)
    }

    fn is_listed(&self, entity: EntityRef) -> bool {
        entity_holder::is_listed(self, entity)
    }

    fn cleared_kind(&self, entity: EntityRef) -> ClearedKind {
        match self.slot(entity) {
            // R3: the TvT middle is a building, not a crown tower, so the clearing removes it: crafted
            // 20261129-075033 drops 5000008 @6002 and 5000009 @6003 (the index skip, end.rs).
            Slot::Tower(t) if t.data().name == Self::KING_TOWER_MIDDLE => ClearedKind::Character,
            Slot::Tower(_) => ClearedKind::Tower,
            Slot::Character(_) => ClearedKind::Character,
            Slot::Projectile(_) | Slot::AreaEffect(_) => ClearedKind::Cleared,
            slot @ Slot::ActionOwner(_) => ClearedKind::Other(slot.class_name()),
        }
    }

    fn is_world_entity(&self, entity: EntityRef) -> bool {
        self.world_entity(entity).is_some()
    }

    fn tower_rows(&self, entity: EntityRef) -> Option<(bool, bool)> {
        self.as_tower(entity)
            .map(|t| (t.data().king, t.data().summoner_tower))
    }

    fn side(&self, entity: EntityRef) -> i32 {
        self.world_entity(entity).expect("a world entity").side()
    }

    fn name(&self, entity: EntityRef) -> String {
        self.world_entity(entity)
            .expect("a world entity")
            .name()
            .to_owned()
    }

    fn position(&self, entity: EntityRef) -> (i32, i32) {
        let view = &self.world_entity(entity).expect("a world entity").view;
        (view.x, view.y)
    }

    fn hit_points(&self, entity: EntityRef) -> Option<i32> {
        self.world_entity(entity)?
            .hit_points
            .as_ref()
            .map(|hp| hp.hit_points)
    }

    fn moves(&self, entity: EntityRef) -> bool {
        matches!(self.slot(entity), Slot::Character(c) if c.entity.has_movement_component())
    }

    fn stop_moving(&mut self, entity: EntityRef) {
        if self.moves(entity) {
            character_entity::switch_component(self, entity, character_entity::MOVEMENT_SLOT, false);
        }
    }

    fn expire_area_effect(&mut self, entity: EntityRef) {
        if let Some(area_effect) = self.as_aoe_mut(entity) {
            area_effect.end();
        }
    }

    fn arena_width(&self) -> i32 {
        self.tile_map.width_units()
    }

    fn clearing_removal(&mut self, entity: EntityRef) {
        if let Some(area_effect) = self.as_aoe_mut(entity) {
            area_effect.end();
        }
        entity_holder::remove_at_once(self, entity);
    }

    /// The hit queue's clearing kill of `entity`.
    fn clearing_kill(&mut self, entity: EntityRef) -> Built<()> {
        hit_queue::clearing_kill(self, entity);
        Ok(())
    }

    /// The hit queue's circle kill around `entity`.
    fn circle_kill(&mut self, entity: EntityRef, radius: i32) {
        hit_queue::circle_kill(self, entity, radius);
    }

    /// The hit queue's drain of a tower by `damage`.
    fn drain(&mut self, entity: EntityRef, damage: i32) {
        hit_queue::drain(self, entity, damage);
    }

    fn set_hits_held(&mut self, held: bool) {
        self.hits_held = held;
    }

    /// libg LogicBattle_finish 0x1008f64 ends the Augment component (0xff8e7c) with the battle: no wave opens after it.
    fn set_match_ended(&mut self, ended: bool) {
        self.match_ended = ended;
        if ended && let Some(augment) = self.augment.as_mut() {
            augment.end();
        }
    }

    // Native-derived: clan war admission.
    /// libg 0xe19a7c, the battle's end: when the battle settings' game mode type is 7 (0xdf4760),
    /// each of the two players gets a roll of 1..100 (0x11d2480, the battle random), handed to
    /// 0xe00018 with 125; no battle state reads it.
    fn draw_at_end(&mut self) {
        if !self.clan_war {
            return;
        }
        for _ in 0..2 {
            self.random.next(99, "native: battle end 0xe1a15c, a clan-war roll of 1..100");
        }
    }

    fn tiebreak_step_end(&mut self) {
        hit_queue::drain_typed_hits(self);
        entity_holder::cleanup(self);
    }

    fn holder_cleanup(&mut self) {
        entity_holder::cleanup(self);
    }

    fn draw(&mut self, range: i32, caller: &'static str) -> i32 {
        self.random.next(range, caller)
    }
}
