//! `forward_target_views!(Host, field)`: a test host that is the arena of its `World` field.

macro_rules! forward_target_views {
    ($host:ty, $field:ident) => {
        impl crsim_core::pathfinding::grid_entities::GridEntities for $host {
            fn grid(
                &self,
                entity: crsim_core::pathfinding::grid_entities::EntityRef,
            ) -> &crsim_core::pathfinding::grid_entity::GridEntity {
                crsim_core::pathfinding::grid_entities::GridEntities::grid(&self.$field, entity)
            }

            fn grid_mut(
                &mut self,
                entity: crsim_core::pathfinding::grid_entities::EntityRef,
            ) -> &mut crsim_core::pathfinding::grid_entity::GridEntity {
                crsim_core::pathfinding::grid_entities::GridEntities::grid_mut(
                    &mut self.$field,
                    entity,
                )
            }
        }

        impl crsim_core::pathfinding::target::target_view::TargetViews for $host {
            fn view(
                &self,
                entity: crsim_core::pathfinding::grid_entities::EntityRef,
            ) -> &crsim_core::pathfinding::target::target_view::TargetView {
                crsim_core::pathfinding::target::target_view::TargetViews::view(
                    &self.$field,
                    entity,
                )
            }

            fn view_mut(
                &mut self,
                entity: crsim_core::pathfinding::grid_entities::EntityRef,
            ) -> &mut crsim_core::pathfinding::target::target_view::TargetView {
                crsim_core::pathfinding::target::target_view::TargetViews::view_mut(
                    &mut self.$field,
                    entity,
                )
            }

            fn accepts_host(
                &self,
                entity: crsim_core::pathfinding::grid_entities::EntityRef,
                asker: Option<crsim_core::pathfinding::grid_entities::EntityRef>,
                area_query: bool,
            ) -> bool {
                crsim_core::pathfinding::target::target_view::TargetViews::accepts_host(
                    &self.$field,
                    entity,
                    asker,
                    area_query,
                )
            }
        }
    };
}

pub(crate) use forward_target_views;
