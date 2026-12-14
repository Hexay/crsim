//! The targeting visit tests' scene and its `Queries`: a Knight walking at a princess tower, a hit sink
//! and a selection that answer from the test.

use crsim_core::pathfinding::grid_entities::EntityRef;
use crsim_core::pathfinding::grid_entity_state::MOVING;
use crsim_core::pathfinding::r#move::movement_state::MovementState;
use crsim_core::pathfinding::state::state_setter::{self, StateSetter};
use crsim_core::pathfinding::target::reference_validator;
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_outcome::TargetingOutcome;
use crsim_core::pathfinding::target::targeting_queries::TargetingQueries;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use crsim_core::pathfinding::target::targeting_visit;
use crsim_core::pathfinding::target::validator_queries::StandardValidatorQueries;

use super::forward::forward_target_views;
use super::{World, bits};

#[derive(Default)]
pub struct Queries {
    pub w: World,
    /// `[sequenceIndex, extra, last]` per hit.
    pub hits: Vec<[i32; 3]>,
    pub selection: Option<EntityRef>,
    pub selection_calls: i32,
    /// The attack sequence step the on-starting-attack action saw, one entry per run.
    pub action_saw_step: Vec<i32>,
    pub next_step: i32,
    /// What the sink answers: true means nothing landed.
    pub nothing_lands: bool,
    /// Some: a setter that records the request and applies nothing; None: the bare guard.
    pub requested: Option<Vec<i32>>,
}

forward_target_views!(Queries, w);

impl TargetingQueries for Queries {
    fn on_starting_attack(&mut self, t: &mut TargetingState) {
        self.action_saw_step.push(t.attack_sequence_index);
    }

    fn next_attack_sequence_step(&self, _attack_timer_ms: i32) -> i32 {
        self.next_step
    }

    fn run_selection(
        &mut self,
        _t: &mut TargetingState,
        _outcome: &mut TargetingOutcome,
    ) -> Option<EntityRef> {
        self.selection_calls += 1;
        self.selection
    }

    fn validate_reference(&self, t: &TargetingState, mode: i32) -> bool {
        reference_validator::validate(t, t.reference, mode, self, &StandardValidatorQueries)
    }

    fn hit(
        &mut self,
        _t: &mut TargetingState,
        _target: Option<EntityRef>,
        sequence_index: i32,
        extra_targets: i32,
        last: bool,
    ) -> bool {
        self.hits
            .push([sequence_index, extra_targets, i32::from(last)]);
        self.nothing_lands
    }

    fn set_state(
        &mut self,
        _t: &mut TargetingState,
        _movement: Option<&mut MovementState>,
        entity: EntityRef,
        new_state: i32,
    ) {
        if let Some(requested) = self.requested.as_mut() {
            requested.push(new_state);
            return;
        }
        state_setter::guarded().set_state(self, entity, new_state);
    }
}

pub struct VisitFixture {
    pub q: Queries,
    pub knight: TargetingState,
    pub unit: EntityRef,
    pub movement: MovementState,
    pub outcome: TargetingOutcome,
    pub tower: EntityRef,
}

pub fn set_up() -> VisitFixture {
    let mut q = Queries::default();
    let mut unit = World::entity("owner", 7, 0, 3500, 24000, 500);
    unit.flag_bits = bits();
    unit.state = MOVING;
    unit.targetable = 1;
    let unit = q.w.add(unit, None);

    let mut knight = TargetingState::new(
        unit,
        TargetingConfig::for_unit(1200, 5500, 500, 1200, 700, true, false),
    );
    knight.movement_component_active = true;

    let mut tower = World::entity("PrincessTower_1_1", 5, 1, 3500, 25500, 1000);
    tower.flag_bits = bits();
    tower.building = true;
    tower.king_candidate = 1;
    tower.targetable = 1;
    let tower = q.w.add(
        tower,
        Some(TargetingConfig::tower(
            "PrincessTower",
            7500,
            7500,
            1000,
            800,
            0,
            true,
        )),
    );
    q.selection = Some(tower);
    VisitFixture {
        q,
        knight,
        unit,
        movement: MovementState::new(),
        outcome: TargetingOutcome::default(),
        tower,
    }
}

impl VisitFixture {
    pub fn visit(&mut self) {
        self.outcome.clear();
        targeting_visit::targeting_visit(
            &mut self.knight,
            self.unit,
            Some(&mut self.movement),
            &mut self.q,
            &mut self.outcome,
        );
    }
}
