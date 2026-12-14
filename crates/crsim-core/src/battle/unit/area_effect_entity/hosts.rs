//! The host objects an area effect hands its actions, as host structs (split from owner.rs).

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_owner::name_of;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::area_effect_binding::AreaEffectBinding;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_spawns;
use crate::battle::unit::world_entity::build_action as build_world_action;
use crate::battle::unit::world_observer::EventValue;
use crate::pathfinding::grid_entities::EntityRef;

use super::{binding, build_action};

/// The area effect's `GhostEvo.SummonHost`.
pub struct AreaEffectGhostSummonHost<'a> {
    pub w: &'a mut BattleWorld,
    pub me: EntityRef,
}

impl AreaEffectGhostSummonHost<'_> {
    pub fn spawn_summon(&mut self, row: &str, reference: Option<EntityRef>, x: i32, y: i32) {
        character_spawns::ghost_summon(self.w, self.me, row, reference, x, y);
    }
}

/// The anonymous
/// WorldResolvedObjectsHost; the base class's own methods come from its owner.
pub struct AreaEffectResolvedObjectsHost<'a> {
    pub w: &'a mut BattleWorld,
    pub me: EntityRef,
    pub action: ActionRef,
}

impl AreaEffectResolvedObjectsHost<'_> {
    pub fn team(&self) -> i32 {
        self.w.aoe(self.me).side & 1
    }

    pub fn row_name(&self) -> String {
        self.w.aoe(self.me).data.name.clone()
    }

    pub fn heading(&self) -> i32 {
        0
    }

    pub fn x(&self) -> i32 {
        self.w.aoe(self.me).x
    }

    pub fn y(&self) -> i32 {
        self.w.aoe(self.me).y
    }

    pub fn owner_binding(&self) -> AreaEffectBinding<'_> {
        binding(self.w, self.me)
    }

    pub fn owner_holder(&self) -> EntityRef {
        self.me
    }
}

/// The anonymous WorldShapeSelectorHost.
pub struct AreaEffectShapeSelectorHost<'a> {
    pub w: &'a mut BattleWorld,
    pub me: EntityRef,
}

impl AreaEffectShapeSelectorHost<'_> {
    pub fn around(&mut self, radius: i32, filter: &GameObjectFilter) -> Vec<EntityRef> {
        self.w.shape_query_area(self.me, radius, filter)
    }

    pub fn owner_x(&self) -> i32 {
        self.w.aoe(self.me).x
    }

    pub fn owner_y(&self) -> i32 {
        self.w.aoe(self.me).y
    }

    pub fn schedule_on_owner(&mut self, action: &str, cause: Option<EntityRef>, context: Option<ContextRef>) {
        let built = build_action(self.w, self.me, action);
        action_holder::schedule_with_context(self.w, self.me, built, OWN_DELAY, false, cause, context);
    }

    pub fn selector_started(&mut self, action: ActionRef, phase: i32, due: &[i32]) {
        let (tick, id, name) = (self.w.tick(), self.w.base_id(self.me), name_of(self.w, action));
        self.w.events.selector_started(tick, id, &name, phase, due);
    }

    /// `step` comes rendered: ShapeSelector's step type lives in the action module.
    pub fn selector_stepped(&mut self, action: ActionRef, step: EventValue) {
        let (tick, id, name) = (self.w.tick(), self.w.base_id(self.me), name_of(self.w, action));
        self.w.events.selector_stepped(tick, id, &name, step);
    }
}

/// The anonymous LaserBallHost.
pub struct AreaEffectLaserBallHost<'a> {
    pub w: &'a mut BattleWorld,
    pub me: EntityRef,
}

impl AreaEffectLaserBallHost<'_> {
    pub fn detect(&mut self, radius: i32, filter: &GameObjectFilter) -> Vec<i32> {
        let mut ids = Vec::new();
        for entity in self.w.shape_query_area(self.me, radius, filter) {
            ids.push(self.w.base_id(entity));
        }
        ids
    }

    /// Gotcha: an absent target panics.
    pub fn schedule(&mut self, target_id: i32, action: ActionRef) {
        let target = self.w.live_object(target_id).expect("a live laser target");
        let name = name_of(self.w, action);
        let built = build_world_action(self.w, target, &name);
        action_holder::schedule_caused(self.w, target, built, OWN_DELAY, false, Some(self.me));
    }

    pub fn laser_started(&mut self, action: ActionRef, phase: i32, timer_ms: i32) {
        let (tick, id, name) = (self.w.tick(), self.w.base_id(self.me), name_of(self.w, action));
        self.w.events.laser_started(tick, id, &name, phase, timer_ms);
    }

    /// Gotcha: a missing target panics.
    #[allow(clippy::too_many_arguments)]
    pub fn laser_fired(
        &mut self,
        _action: ActionRef,
        count: i32,
        index: i32,
        targets: &[i32],
        scheduled: Option<ActionRef>,
        timer_before: i32,
        timer_after: i32,
    ) {
        let mut objects = Vec::new();
        for &id in targets {
            let object = self.w.live_object(id).expect("a live laser target");
            objects.push(self.w.base_id(object));
        }
        let scheduled = scheduled.map(|s| name_of(self.w, s));
        let (tick, id) = (self.w.tick(), self.w.base_id(self.me));
        self.w.events.laser_fired(tick, id, count, index, &objects, scheduled.as_deref(), timer_before, timer_after);
    }
}

/// The anonymous SpawnGuard.Maker.
pub struct AreaEffectGuardMaker<'a> {
    pub w: &'a mut BattleWorld,
    pub me: EntityRef,
}

impl AreaEffectGuardMaker<'_> {
    pub fn make_guard(&mut self, guard_action: ActionRef, phase: i32) {
        character_spawns::spawn_guard(self.w, self.me, guard_action, phase);
    }

    pub fn first_stepped(&mut self, guard_action: ActionRef) {
        let (tick, id, name) = (self.w.tick(), self.w.base_id(self.me), name_of(self.w, guard_action));
        self.w.events.guard_first_stepped(tick, id, &name);
    }
}
