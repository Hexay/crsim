//! The holder's view of the world: each slot's BattleEntity hooks, dispatched to the per-class fns
//! (TowerEntity, CharacterEntity, WorldEntity, ProjectileEntity, AreaEffectEntity), its components,
//! its actions (`actions()`: the owner's ActionHolder, NONE while none is made), and the world's
//! own passes around the tick (passes.rs).

use crate::battle::action::action_holder;
use crate::battle::battle_component::BattleComponents;
use crate::battle::battle_entity::{BattleEntities, BattleEntity};
use crate::battle::data::client_17_456;
use crate::battle::entity_actions::EntityActions;
use crate::battle::entity_holder::EntityHolder;
use crate::battle::holder_passes::HolderPasses;
use crate::battle::projectile::projectile_entity;
use crate::battle::unit::area_effect_entity;
use crate::battle::unit::buff_component;
use crate::battle::unit::character_entity;
use crate::battle::unit::tower_entity;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;

use super::{BattleWorld, Slot};

impl BattleEntities for BattleWorld {
    fn holder(&self) -> &EntityHolder {
        &self.holder
    }

    fn holder_mut(&mut self) -> &mut EntityHolder {
        &mut self.holder
    }

    fn base(&self, entity: EntityRef) -> &BattleEntity {
        self.slot(entity).base()
    }

    fn base_mut(&mut self, entity: EntityRef) -> &mut BattleEntity {
        self.slot_mut(entity).base_mut()
    }

    fn before_registration_visit(&mut self, entity: EntityRef) {
        if self.as_we(entity).is_some() {
            world_entity::before_registration_visit(self, entity);
        }
    }

    fn on_registered(&mut self, entity: EntityRef) {
        match self.slot(entity) {
            Slot::Tower(_) | Slot::Character(_) => world_entity::on_registered(self, entity),
            Slot::Projectile(_) => projectile_entity::on_registered(self, entity),
            Slot::AreaEffect(_) => area_effect_entity::on_registered(self, entity),
            Slot::ActionOwner(_) => {}
        }
    }

    // 17.456 ObjectManager_update 0x12b2938 admits in arrival order.
    fn admits_in_arrival_order(&self) -> bool {
        client_17_456::plays(self.records().tables().version())
    }

    fn released_at_fold(&mut self, entity: EntityRef) {
        match self.slot(entity) {
            Slot::Tower(_) | Slot::Character(_) => world_entity::released_at_fold(self, entity),
            Slot::AreaEffect(_) => area_effect_entity::released_at_fold(self, entity),
            Slot::Projectile(_) | Slot::ActionOwner(_) => {}
        }
    }

    fn entity_removed(&mut self, entity: EntityRef, removed: EntityRef) {
        match self.slot(entity) {
            Slot::Tower(_) | Slot::Character(_) => world_entity::entity_removed(self, entity, removed),
            Slot::Projectile(_) => projectile_entity::entity_removed(self, entity, removed),
            Slot::AreaEffect(a) => {
                // libg 0x129f6d0 clears the follow and keeps the last place.
                if a.follow == Some(removed)
                    && a.countdown > 0
                    && matches!(self.slot(removed), Slot::Projectile(_))
                    && !client_17_456::plays(self.records().tables().version())
                {
                    crate::refuse!(
                        "the area effect {} outlives the projectile it follows, which is not modelled",
                        a.data.name
                    );
                }
                self.aoe_mut(entity).entity_removed(removed)
            }
            Slot::ActionOwner(_) => {}
        }
    }

    fn parent_removed(&mut self, entity: EntityRef, removed: EntityRef) {
        if self.as_ch(entity).is_some() {
            character_entity::parent_removed(self, entity, removed);
        }
    }

    fn pre_hook(&mut self, entity: EntityRef) {
        if self.as_we(entity).is_some() {
            world_entity::pre_hook(self, entity);
        }
    }

    fn add_tag_fold(&mut self, entity: EntityRef) {
        if self.as_we(entity).is_some() {
            world_entity::add_tag_fold(self, entity);
        }
    }

    fn post_hook(&mut self, entity: EntityRef) {
        match self.slot(entity) {
            Slot::Tower(_) => tower_entity::post_hook(self, entity),
            Slot::Character(_) => character_entity::post_hook(self, entity),
            Slot::Projectile(_) => projectile_entity::post_hook(self, entity),
            Slot::AreaEffect(_) => area_effect_entity::post_hook(self, entity),
            Slot::ActionOwner(_) => {}
        }
    }

    fn leaving(&mut self, entity: EntityRef) {
        match self.slot(entity) {
            Slot::Character(_) => character_entity::leaving(self, entity),
            _ => self.actions_leaving(entity),
        }
    }

    fn is_removable(&mut self, entity: EntityRef) -> bool {
        match self.slot(entity) {
            Slot::Tower(_) | Slot::Character(_) => world_entity::is_removable(self, entity),
            Slot::Projectile(p) => p.is_removable(),
            Slot::AreaEffect(a) => a.is_removable(),
            Slot::ActionOwner(o) => o.is_removable(),
        }
    }
}

impl BattleComponents for BattleWorld {
    fn refresh_component(&mut self, entity: EntityRef, slot: i32) {
        if slot == character_entity::MOVEMENT_SLOT
            && let Some(c) = self.as_ch_mut(entity)
        {
            c.refresh_movement();
        }
    }

    fn visit_component(&mut self, entity: EntityRef, slot: i32) {
        match (self.slot(entity), slot) {
            (Slot::Tower(_) | Slot::Character(_), buff_component::SLOT) => buff_component::visit(self, entity),
            (Slot::Tower(_), tower_entity::TARGETING_SLOT) => traced_targeting(self, entity, tower_entity::visit_targeting),
            (Slot::Tower(_), tower_entity::HIT_POINTS_SLOT) => tower_entity::visit_hit_points(self, entity),
            (Slot::Character(_), character_entity::TARGETING_SLOT) => {
                traced_targeting(self, entity, character_entity::visit_targeting)
            }
            (Slot::Character(_), character_entity::MOVEMENT_SLOT) => character_entity::visit_movement(self, entity),
            (Slot::Character(_), character_entity::HIT_POINTS_SLOT) => {
                character_entity::visit_hit_points(self, entity)
            }
            (s, _) => unreachable!("{} has no component in slot {slot}", s.class_name()),
        }
    }
}

/// The targeting visit, tracing a changed reference as libg's Targeting_setReference.
fn traced_targeting(w: &mut BattleWorld, entity: EntityRef, visit: fn(&mut BattleWorld, EntityRef)) {
    if !w.events.tracing() {
        return visit(w, entity);
    }
    let before = w.we(entity).targeting.reference;
    visit(w, entity);
    let after = w.we(entity).targeting.reference;
    if after != before {
        crate::trace!(w, "Targeting_setReference", w.base_id(entity), after.map(|a| w.base_id(a)), before.map(|b| w.base_id(b)));
    }
}

/// `entity.actions()`: the hooks reach an owner's holder only once it is made.
fn has_actions(w: &BattleWorld, entity: EntityRef) -> bool {
    action_holder::holder(w, entity).is_some()
}

impl EntityActions for BattleWorld {
    fn actions_pending_pass(&mut self, entity: EntityRef, phase: i32) {
        if has_actions(self, entity) {
            action_holder::pending_pass(self, entity, phase);
        }
    }

    fn actions_run_pass(&mut self, entity: EntityRef, tick: i32) {
        if has_actions(self, entity) {
            action_holder::run_pass(self, entity, tick);
        }
    }

    fn actions_end_of_tick(&mut self, entity: EntityRef) {
        if has_actions(self, entity) {
            action_holder::end_of_tick(self, entity);
        }
    }

    fn actions_object_left(&mut self, entity: EntityRef, left_id: i32) {
        if has_actions(self, entity) {
            action_holder::object_left(self, entity, left_id);
        }
    }

    fn actions_child_spawned(&mut self, entity: EntityRef, child_id: i32) {
        if has_actions(self, entity) {
            action_holder::child_spawned(self, entity, child_id);
        }
    }

    fn actions_instigator_left(&mut self, entity: EntityRef, left: EntityRef) {
        if has_actions(self, entity) {
            action_holder::instigator_left(self, entity, left);
        }
    }

    fn actions_leaving(&mut self, entity: EntityRef) {
        if has_actions(self, entity) {
            action_holder::leaving(self, entity);
        }
    }

    fn actions_released(&mut self, entity: EntityRef) {
        if has_actions(self, entity) {
            action_holder::released(self, entity);
        }
    }
}

impl HolderPasses for BattleWorld {
    fn pre_pass(&mut self, tick: i32, snapshot: &[EntityRef]) {
        BattleWorld::pre_pass(self, tick, snapshot);
    }

    fn passes_entity_removed(&mut self, removed: EntityRef) {
        BattleWorld::entity_removed(self, removed);
    }

    fn after_post_hooks(&mut self) {
        BattleWorld::after_post_hooks(self);
    }

    fn drain_again(&mut self) -> bool {
        BattleWorld::drain_again(self)
    }

    fn post_pass(&mut self, tick: i32) {
        BattleWorld::post_pass(self, tick);
    }

    fn spawn_tick_countdown_skipped(&mut self, entity: EntityRef) {
        if self.spawn_tick_skips.is_none() || !has_actions(self, entity) {
            return;
        }
        let names: Vec<String> = action_holder::pending_names(self, entity);
        if let Some(seen) = self.spawn_tick_skips.as_mut() {
            seen.extend(names);
        }
    }
}
