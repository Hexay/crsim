//! Shared fixture of the movement visit tests: one ground unit, a stub query set, one visit.

use crsim_core::pathfinding::grid::cell_grid::CellGrid;
use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::grid_entity_state as states;
use crsim_core::pathfinding::r#move::movement_chain::MovementChain;
use crsim_core::pathfinding::r#move::movement_config::MovementConfig;
use crsim_core::pathfinding::r#move::movement_globals::MovementGlobals;
use crsim_core::pathfinding::r#move::movement_state::MovementState;
use crsim_core::pathfinding::r#move::movement_visit;
use crsim_core::pathfinding::r#move::reference_point::ReferencePoint;

use super::stub::StubMovementQueries;
use super::support::{WIDTH, standard_grid};

const TOWER: ReferencePoint = ReferencePoint { x: 3500, y: 25500 };

pub struct F {
    pub arena: GridArena,
    pub owner: EntityRef,
    pub component: MovementState,
    pub queries: StubMovementQueries,
    pub grid: CellGrid,
}

pub fn setup() -> F {
    let mut component = MovementState::for_side(0, 3500, 10000);
    component.route_dir_x = 81;
    component.route_dir_y = 243;
    let mut arena = GridArena::default();
    let owner = arena.push(GridEntity {
        x: 3500,
        y: 10000,
        dir_x: 0,
        dir_y: 256,
        state: states::MOVING,
        collision_radius: 500,
        mass: 6,
        ..GridEntity::default()
    });
    F {
        arena,
        owner,
        component,
        queries: StubMovementQueries {
            speed_budget: 60,
            push_gate: 1,
            route_request: 0,
            ..StubMovementQueries::default()
        },
        grid: standard_grid(),
    }
}

impl F {
    pub fn visit_with(&mut self, config: &MovementConfig, globals: &MovementGlobals) -> Vec<String> {
        let mut chain =
            MovementChain::with_others(&self.grid, config, globals, Some(&TOWER), Vec::new());
        movement_visit::movement_visit(
            &mut self.component,
            &mut self.arena,
            self.owner,
            None,
            config,
            None,
            &mut self.queries,
            false,
            &mut chain,
        );
        chain.markers().to_vec()
    }

    pub fn visit(&mut self) -> Vec<String> {
        let config = MovementConfig::for_ground_unit();
        self.visit_with(&config, &MovementGlobals::for_standard_arena(WIDTH))
    }

    pub fn o(&mut self) -> &mut GridEntity {
        &mut self.arena.entities[self.owner.index()]
    }
}
