//! A state change the movement visit requests runs through the owner's GridStateSetter on the
//! visit's own component (the character's movement requests → the setter's state change → enter
//! MOVING → the setter's route preparation → the chains'), so the route is prepared inside the visit.

#[path = "pathfinding_move_stub/mod.rs"]
mod stub;
#[path = "pathfinding_move_support/mod.rs"]
mod support;

use crsim_core::pathfinding::grid::cell_grid::CellGrid;
use crsim_core::pathfinding::grid::route::Route;
use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::grid_entity_state as states;
use crsim_core::pathfinding::grid_state_setter::{GridStateSetter, GridStateSetterHost};
use crsim_core::pathfinding::r#move::movement_chain::MovementChain;
use crsim_core::pathfinding::r#move::movement_config::MovementConfig;
use crsim_core::pathfinding::r#move::movement_globals::MovementGlobals;
use crsim_core::pathfinding::r#move::movement_requests::{MovementRequests, NoRequests};
use crsim_core::pathfinding::r#move::movement_state::MovementState;
use crsim_core::pathfinding::r#move::movement_visit;
use crsim_core::pathfinding::r#move::reference_point::ReferencePoint;
use crsim_core::pathfinding::state::state_timers::StateTimers;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use stub::StubMovementQueries;
use support::{WIDTH, bits, no_tables, standard_grid};

const OWNER: EntityRef = EntityRef(0);
const TOWER: ReferencePoint = ReferencePoint { x: 3500, y: 25500 };
/// Column 7 row 20, centred on the owner.
const LANDING_NODE: i32 = 20 * WIDTH + 7;

/// The owner's requests: its setter, and what its fresh chains answer.
struct Requests {
    setter: GridStateSetter,
    timers: StateTimers,
    answers: StubMovementQueries,
    /// `(state, route size)` the held component had right after each request.
    seen: Vec<(i32, i32)>,
    inner_markers: Vec<String>,
}

/// The setter's host for one request: the visit's component, handed in by the request.
struct Host<'r> {
    movement: Option<&'r mut MovementState>,
    timers: &'r mut StateTimers,
    answers: &'r mut StubMovementQueries,
    inner_markers: &'r mut Vec<String>,
}

impl GridStateSetterHost<GridArena> for Host<'_> {
    fn movement(&mut self) -> Option<&mut MovementState> {
        self.movement.as_deref_mut()
    }

    fn targeting(&mut self) -> Option<&mut TargetingState> {
        None
    }

    fn casting_timers(&mut self) -> &mut StateTimers {
        self.timers
    }

    fn prepare_route(&mut self, w: &mut GridArena) {
        let (grid, config) = (standard_grid(), MovementConfig::for_ground_unit());
        let globals = MovementGlobals::for_standard_arena(WIDTH);
        let mut chain = MovementChain::with_others(&grid, &config, &globals, Some(&TOWER), vec![]);
        let movement = self.movement.as_deref_mut().expect("movement");
        chain.prepare_route(movement, w, OWNER, &mut *self.answers);
        self.inner_markers.extend_from_slice(chain.markers());
    }
}

impl MovementRequests<GridArena> for Requests {
    fn request_state(&mut self, w: &mut GridArena, component: &mut MovementState, state: i32) {
        let mut host = Host {
            movement: Some(&mut *component),
            timers: &mut self.timers,
            answers: &mut self.answers,
            inner_markers: &mut self.inner_markers,
        };
        self.setter.set_state(w, &mut host, OWNER, state);
        self.seen.push((w.entities[0].state, component.route.size()));
    }
}

struct F {
    arena: GridArena,
    component: MovementState,
    visit_queries: StubMovementQueries,
    grid: CellGrid,
}

/// A jumping unit standing on its landing node, so this visit lands.
fn landing() -> F {
    let mut arena = GridArena::default();
    arena.push(GridEntity {
        flag_bits: bits(),
        name: "owner".into(),
        x: 3750,
        y: 10250,
        dir_x: 0,
        dir_y: 256,
        state: states::JUMPING,
        collision_radius: 500,
        movement_active: true,
        ..GridEntity::default()
    });
    let mut component = MovementState::for_side(0, 3750, 10250);
    component.route = Route::of(&[LANDING_NODE]);
    component.jump_total_distance = 1000;
    F {
        arena,
        component,
        visit_queries: StubMovementQueries {
            speed_budget: 60,
            route_request: 0,
            ..StubMovementQueries::default()
        },
        grid: standard_grid(),
    }
}

fn requests() -> Requests {
    Requests {
        setter: GridStateSetter::new(OWNER, -1, None),
        timers: StateTimers::default(),
        answers: StubMovementQueries {
            search_result: Route::of(&[50 * WIDTH + 7, 50 * WIDTH + 7, 21 * WIDTH + 7]),
            endpoint: (7 << 16) | 50,
            farther: 1,
            ..StubMovementQueries::default()
        },
        seen: Vec::new(),
        inner_markers: Vec::new(),
    }
}

impl F {
    fn visit<R: MovementRequests<GridArena>>(&mut self, requests: &mut R) -> Vec<String> {
        let (config, globals) = (
            MovementConfig::for_ground_unit(),
            MovementGlobals::for_standard_arena(WIDTH),
        );
        let mut chain =
            MovementChain::with_others(&self.grid, &config, &globals, Some(&TOWER), Vec::new())
                .with_requests(requests);
        movement_visit::movement_visit(
            &mut self.component,
            &mut self.arena,
            OWNER,
            None,
            &config,
            None,
            &mut self.visit_queries,
            false,
            &mut chain,
        );
        chain.markers().to_vec()
    }
}

#[test]
fn landing_a_jump_enters_moving_and_prepares_the_route_inside_the_visit() {
    if no_tables() {
        return;
    }
    let mut f = landing();
    let mut requests = requests();
    let markers = f.visit(&mut requests);
    assert_eq!(markers.last().map(String::as_str), Some("set_state_moving"));
    assert_eq!(f.arena.entities[0].state, states::MOVING);
    // Searched from the landing cell to the endpoint near the tower, deduplicated, leading away.
    assert_eq!(requests.answers.searches, vec![[7, 20, 7, 50, 1]]);
    assert_eq!(requests.seen, vec![(states::MOVING, 2)]);
    assert_eq!(f.component.route, Route::of(&[50 * WIDTH + 7, 21 * WIDTH + 7]));
    assert_eq!(f.component.route_leads_away, 1);
    let wanted = ["endpoint", "owner_side", "ground", "search", "farther", "direction_init"];
    let mut inner = requests.inner_markers.iter().map(String::as_str);
    assert!(wanted.iter().all(|m| inner.any(|seen| seen == *m)));
}

#[test]
fn without_requests_the_landing_is_only_recorded() {
    if no_tables() {
        return;
    }
    let mut f = landing();
    let markers = f.visit(&mut NoRequests);
    assert_eq!(markers.last().map(String::as_str), Some("set_state_moving"));
    assert_eq!(f.arena.entities[0].state, states::JUMPING);
    assert_eq!(f.component.route, Route::of(&[LANDING_NODE]));
}

#[test]
fn a_no_move_tag_stands_the_unit_and_its_entry_empties_the_held_route() {
    if no_tables() {
        return;
    }
    let mut f = landing();
    f.arena.entities[0].state = states::MOVING;
    f.arena.entities[0].flags |= bits().no_move();
    f.component.route = Route::of(&[LANDING_NODE, 21 * WIDTH + 7]);
    f.component.route_leads_away = 1;
    let mut requests = requests();
    let markers = f.visit(&mut requests);
    assert!(markers.iter().any(|m| m == "set_state_standing"));
    assert_eq!(requests.seen, vec![(states::STANDING, 0)]);
    assert!(f.component.route.is_empty());
    assert!(requests.answers.searches.is_empty());
}
