//! The world (`battle_world/arena.rs`) plus a visit's route preparer, which is the only
//! thing it adds; everything else forwards to the world.

use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::state::followed_object::FollowedObjects;
use crate::pathfinding::target::target_view::{TargetView, TargetViews};
use crate::pathfinding::target::targeting_state::TargetingState;

/// `route_preparer` is the visit's `TargetingOutcome.routePreparer` (None if it has none).
pub struct WorldViews<'a, 'p> {
    pub w: &'a mut BattleWorld,
    pub route_preparer: Option<&'p mut dyn FnMut(&mut BattleWorld)>,
}

impl<'a> WorldViews<'a, '_> {
    pub fn new(w: &'a mut BattleWorld) -> Self {
        WorldViews { w, route_preparer: None }
    }
}

impl GridEntities for WorldViews<'_, '_> {
    fn grid(&self, entity: EntityRef) -> &GridEntity {
        self.w.grid(entity)
    }

    fn grid_mut(&mut self, entity: EntityRef) -> &mut GridEntity {
        self.w.grid_mut(entity)
    }

    fn beside_building_answer(&self, entity: EntityRef) -> bool {
        self.w.beside_building_answer(entity)
    }
}

impl FollowedObjects for WorldViews<'_, '_> {
    fn followed_x(&self, object: EntityRef) -> i32 {
        self.w.followed_x(object)
    }

    fn followed_y(&self, object: EntityRef) -> i32 {
        self.w.followed_y(object)
    }
}

impl TargetViews for WorldViews<'_, '_> {
    fn view(&self, entity: EntityRef) -> &TargetView {
        self.w.view(entity)
    }

    fn view_mut(&mut self, entity: EntityRef) -> &mut TargetView {
        self.w.view_mut(entity)
    }

    fn accepts_host(&self, entity: EntityRef, asker: Option<EntityRef>, area_query: bool) -> bool {
        self.w.accepts_host(entity, asker, area_query)
    }

    fn reference_stored(&mut self, t: &mut TargetingState, reference: Option<EntityRef>) {
        self.w.reference_stored(t, reference);
    }

    /// Gotcha: the setter works on a copy `t`; the preparer reads the slot, so `t` stands in for it
    /// over the call (the preparer must see the reference already cleared).
    fn prepare_route(&mut self, t: &TargetingState) {
        if let Some(prepare) = self.route_preparer.as_mut() {
            let slot = &mut self.w.we_mut(t.owner).targeting;
            let saved = std::mem::replace(slot, t.clone());
            prepare(self.w);
            self.w.we_mut(t.owner).targeting = saved;
        }
    }
}
