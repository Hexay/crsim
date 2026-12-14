//! Filter subjects and the resolver candidates.

use super::{BattleWorld, Slot};
use crate::battle::action::run_on_resolved_objects::cone_shape::ConeShape;
use crate::battle::filter::filter_subject::{AREA_EFFECT, PROJECTILE, Subject};
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::entity_filter_subject::EntityFilterSubject;
use crate::battle::unit::kind_only_subject::KindOnlySubject;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::index::spatial_query::SpatialQuery;

const UNMODELLED_OBJECT: &str = "resolves an object other than a character or building, not modelled";

impl BattleWorld {
    /// Every slot class is one of the four entity kinds, so its
    /// "a filter over X is not modelled" refusal cannot fire.
    pub fn filter_subjects(&self) -> Vec<Subject<'_>> {
        let mut subjects = Vec::new();
        for &entity in self.holder.entities() {
            let subject = match self.slot(entity) {
                Slot::Tower(_) | Slot::Character(_) => Subject::Entity(EntityFilterSubject::new(
                    self,
                    world_entity::filter_subject(self, entity),
                )),
                Slot::Projectile(p) => Subject::Kind(KindOnlySubject::new(PROJECTILE, p.side & 1)),
                Slot::ActionOwner(o) => Subject::Kind(KindOnlySubject::new(AREA_EFFECT, o.side & 1)),
                Slot::AreaEffect(a) => Subject::Kind(KindOnlySubject::new(AREA_EFFECT, a.side & 1)),
            };
            subjects.push(subject);
        }
        subjects
    }

    pub fn filtered_entities(&self, filter: &GameObjectFilter, team: i32, row_name: &str) -> Vec<EntityRef> {
        let mut out = Vec::new();
        for &entity in self.holder.entities() {
            if self.as_we(entity).is_some()
                && filter
                    .matches(&EntityFilterSubject::new(self, world_entity::filter_subject(self, entity)), team, row_name)
                    .unwrap_or_else(|r| std::panic::panic_any(r))
            {
                out.push(entity);
            }
        }
        out
    }

    pub fn resolver_candidates(
        &self,
        filter: &GameObjectFilter,
        team: i32,
        row_name: &str,
        action: &str,
    ) -> Vec<EntityRef> {
        let mut out = Vec::new();
        for subject in self.filter_subjects() {
            let Subject::Entity(entity) = subject else {
                if filter.matches(&subject, team, row_name).unwrap_or_else(|r| std::panic::panic_any(r)) {
                    crate::refuse!("{action} {UNMODELLED_OBJECT}");
                }
                continue;
            };
            if filter.matches(&entity, team, row_name).unwrap_or_else(|r| std::panic::panic_any(r)) {
                out.push(entity.entity);
            }
        }
        out
    }

    pub fn resolver_candidates_asker(
        &self,
        filter: &GameObjectFilter,
        team: i32,
        row_name: &str,
        action: &str,
        asker: EntityRef,
    ) -> Vec<EntityRef> {
        let asker_id = self.base_id(asker);
        let mut out = Vec::new();
        for subject in self.filter_subjects() {
            let Subject::Entity(entity) = subject else {
                if filter.matches_by_asker_id(&subject, team, row_name, false, asker_id) {
                    crate::refuse!("{action} {UNMODELLED_OBJECT}");
                }
                continue;
            };
            if filter.matches_by_asker_id(&entity, team, row_name, entity.entity == asker, asker_id) {
                out.push(entity.entity);
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    pub fn resolver_cone_candidates(
        &self,
        x: i32,
        y: i32,
        heading: i32,
        cone: &ConeShape,
        filter: &GameObjectFilter,
        team: i32,
        row_name: &str,
        asker: EntityRef,
    ) -> Vec<EntityRef> {
        let found = self.index.query(self, SpatialQuery::new(x, y, cone.radius, 0, false, true, 0, -1));
        let mut out = Vec::new();
        let Some(found) = found else {
            return out;
        };
        let asker_id = self.base_id(asker);
        let direction = cone.direction(heading);
        for &view in &found {
            let entity = self.entity_of(view);
            let subject = EntityFilterSubject::new(self, world_entity::filter_subject(self, entity));
            let v = self.grid(view);
            if filter.matches_by_asker_id(&subject, team, row_name, entity == asker, asker_id)
                && cone.keeps(direction, v.x - x, v.y - y, v.collision_radius)
            {
                out.push(entity);
            }
        }
        self.index.release(Some(&found));
        out
    }
}
