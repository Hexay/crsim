//! WorldViews plus one stand-in view, the asker built fresh for a query that has
//! no entity of its own (ProjectileEntity.areaOwner's GridEntity), answered for the asker's ref.

use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_entity;
use crate::battle::unit::combat_gate::WorldViews;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::target::target_view::{TargetView, TargetViews};
use crate::pathfinding::target::targeting_state::TargetingState;

pub struct AskerViews<'a, 'p> {
    pub inner: WorldViews<'a, 'p>,
    pub asker: EntityRef,
    pub view: GridEntity,
}

impl<'a> AskerViews<'a, '_> {
    pub fn new(w: &'a mut BattleWorld, asker: EntityRef, view: GridEntity) -> Self {
        AskerViews {
            inner: WorldViews::new(w),
            asker,
            view,
        }
    }

    pub fn w(&mut self) -> &mut BattleWorld {
        self.inner.w
    }
}

impl GridEntities for AskerViews<'_, '_> {
    fn grid(&self, entity: EntityRef) -> &GridEntity {
        if entity == self.asker { &self.view } else { self.inner.grid(entity) }
    }

    fn grid_mut(&mut self, entity: EntityRef) -> &mut GridEntity {
        if entity == self.asker { &mut self.view } else { self.inner.grid_mut(entity) }
    }

    fn beside_building_answer(&self, entity: EntityRef) -> bool {
        self.inner.beside_building_answer(entity)
    }
}

impl TargetViews for AskerViews<'_, '_> {
    fn view(&self, entity: EntityRef) -> &TargetView {
        self.inner.view(entity)
    }

    fn view_mut(&mut self, entity: EntityRef) -> &mut TargetView {
        self.inner.view_mut(entity)
    }

    fn accepts_host(&self, entity: EntityRef, asker: Option<EntityRef>, area_query: bool) -> bool {
        let w: &BattleWorld = self.inner.w;
        match w.slot(entity) {
            Slot::Character(_) if asker == Some(self.asker) => {
                character_entity::accepts_fresh(w, entity, &self.view, area_query)
            }
            _ => self.inner.accepts_host(entity, asker, area_query),
        }
    }

    fn reference_stored(&mut self, t: &mut TargetingState, reference: Option<EntityRef>) {
        self.inner.reference_stored(t, reference);
    }

    fn prepare_route(&mut self, t: &TargetingState) {
        self.inner.prepare_route(t);
    }
}
