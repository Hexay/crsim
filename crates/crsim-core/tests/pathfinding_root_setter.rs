//! Pathfinding root: the grid state setter, through a host holding the components and
//! the setter's callbacks, with RoutingAnswers' fixed search behind the route preparation.

#[path = "pathfinding_move_stub/mod.rs"]
mod stub;
#[path = "pathfinding_move_support/mod.rs"]
mod support;

use std::panic::{AssertUnwindSafe, catch_unwind};

use crsim_core::pathfinding::grid::route::Route;
use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::grid_entity_state as states;
use crsim_core::pathfinding::grid_state_setter::{Casting, GridStateSetter, GridStateSetterHost};
use crsim_core::pathfinding::r#move::movement_chain::MovementChain;
use crsim_core::pathfinding::r#move::movement_config::MovementConfig;
use crsim_core::pathfinding::r#move::movement_globals::MovementGlobals;
use crsim_core::pathfinding::r#move::movement_state::MovementState;
use crsim_core::pathfinding::r#move::reference_point::ReferencePoint;
use crsim_core::pathfinding::state::state_setter::StateSetter;
use crsim_core::pathfinding::state::state_timers::StateTimers;
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use stub::StubMovementQueries;
use support::{bits, no_tables, standard_grid};

const WIDTH: i32 = 36;
const OWNER: EntityRef = EntityRef(0);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Effect {
    Record,
    FollowUp,
}

#[derive(Default)]
struct Host {
    movement: Option<MovementState>,
    targeting: Option<TargetingState>,
    timers: StateTimers,
    answers: StubMovementQueries,
    reference: Option<ReferencePoint>,
    gates: i32,
    effect: Option<Effect>,
    seen: Vec<String>,
    charge_range: i32,
}

impl GridStateSetterHost<GridArena> for Host {
    fn movement(&mut self) -> Option<&mut MovementState> {
        self.movement.as_mut()
    }

    fn targeting(&mut self) -> Option<&mut TargetingState> {
        self.targeting.as_mut()
    }

    fn casting_timers(&mut self) -> &mut StateTimers {
        &mut self.timers
    }

    fn prepare_route(&mut self, w: &mut GridArena) {
        let (grid, config) = (standard_grid(), MovementConfig::for_ground_unit());
        let globals = MovementGlobals::for_standard_arena(WIDTH);
        let reference = self.reference;
        let mut chain =
            MovementChain::with_others(&grid, &config, &globals, reference.as_ref(), vec![]);
        let movement = self.movement.as_mut().expect("movement");
        chain.prepare_route(movement, w, OWNER, &mut self.answers);
    }

    fn charge_range_from_modifiers(&mut self, _w: &GridArena) -> i32 {
        self.charge_range
    }

    fn casting_combat_gate(&mut self, _w: &mut GridArena, _setter: &GridStateSetter) {
        self.gates += 1;
    }

    fn casting_effect(&mut self, w: &mut GridArena, setter: &GridStateSetter) {
        match self.effect.expect("an effect") {
            Effect::Record => {
                let empty = route(self).is_empty();
                let state = w.entities[0].state;
                self.seen
                    .push(format!("effect in {state} route empty {empty}"));
            }
            Effect::FollowUp => setter.set_state(w, self, OWNER, states::ABILITY_FOLLOW_UP),
        }
    }
}

fn fixture() -> (GridArena, Host) {
    let mut arena = GridArena::default();
    let mut owner = GridEntity::default();
    (owner.flag_bits, owner.name) = (bits(), "owner".into());
    (owner.x, owner.y, owner.collision_radius) = (3500, 10000, 500);
    (owner.movement_active, owner.state) = (true, states::MOVING);
    arena.push(owner);
    let mut movement = MovementState::for_side(0, 3500, 10000);
    movement.route = Route::of(&[48 * WIDTH + 6, 47 * WIDTH + 7, 46 * WIDTH + 7]);
    movement.route_leads_away = 1;
    let mut targeting = TargetingState::new(OWNER, TargetingConfig::default());
    targeting.target_lost_timer_ms = 150;
    let search_result = Route::of(&[50 * WIDTH + 7, 20 * WIDTH + 7, 21 * WIDTH + 7]);
    let endpoint = (7 << 16) | 50;
    let answers = StubMovementQueries {
        search_result,
        endpoint,
        ..StubMovementQueries::default()
    };
    let mut host = Host::default();
    (host.movement, host.targeting, host.answers) = (Some(movement), Some(targeting), answers);
    (arena, host)
}

fn plain() -> GridStateSetter {
    GridStateSetter::new(OWNER, -1, None)
}

fn casting(mut casting: Casting, effect: bool) -> GridStateSetter {
    let mut setter = GridStateSetter::new(OWNER, -1, Some(MovementConfig::for_ground_unit()));
    casting.effect = effect;
    setter.casting = Some(casting);
    setter
}

fn route(host: &Host) -> &Route {
    &host.movement.as_ref().expect("movement").route
}

fn charge(host: &Host) -> i32 {
    host.movement.as_ref().expect("movement").charge_progress
}

fn refusal(run: impl FnOnce()) -> String {
    let payload = catch_unwind(AssertUnwindSafe(run)).expect_err("refused");
    let refusal = payload.downcast_ref::<crsim_tables::Refusal>();
    let message = refusal
        .map(|r| r.0.clone())
        .or(payload.downcast_ref::<String>().cloned());
    message.expect("a message")
}

#[test]
fn attacking_empties_the_route_pathfinding_drops_damage_leaving_attack_clears_timer() {
    if no_tables() {
        return;
    }
    let (mut w, mut host) = fixture();
    plain().set_state(&mut w, &mut host, OWNER, states::ATTACKING);
    assert_eq!(w.entities[0].state, states::ATTACKING);
    assert!(route(&host).is_empty());
    assert_eq!(host.movement.as_ref().unwrap().route_leads_away, 0);
    plain().set_state(&mut w, &mut host, OWNER, states::STANDING);
    assert_eq!(host.targeting.as_ref().unwrap().target_lost_timer_ms, 0);
    for state in [states::SPAWN_PATHFIND, states::INGAME_PATHFIND] {
        let e = &mut w.entities[0];
        (e.state, e.pending_damage_amount) = (states::MOVING, 120);
        e.pending_damage_duration_ms = 300;
        plain().set_state(&mut w, &mut host, OWNER, state);
        let e = &w.entities[0];
        let pending = (e.pending_damage_amount, e.pending_damage_duration_ms);
        assert_eq!(pending, (0, 300));
    }
}

#[test]
fn entering_casting_seeds_the_countdowns_and_leaving_early_leaves_it_pending() {
    if no_tables() {
        return;
    }
    let (mut w, mut host) = fixture();
    let setter = casting(Casting::new(933, 50, false), false);
    setter.set_state(&mut w, &mut host, OWNER, states::CASTING);
    assert_eq!(host.timers.ability_countdown, 18, "933 ms");
    assert_eq!(host.timers.ability_warning_countdown, 1, "50 ms");
    assert_ne!(w.entities[0].pending_flags & bits().casting_ability(), 0);
    assert!(route(&host).is_empty());
    assert_eq!(host.gates, 1);
    setter.set_state(&mut w, &mut host, OWNER, states::STANDING);
    assert!(host.timers.ability_ready);
    let paused = bits().ability_cooldown_paused();
    assert_ne!(w.entities[0].pending_flags & paused, 0);
    assert_eq!(charge(&host), MovementState::CHARGE_INACTIVE);
    assert_eq!(host.gates, 2, "into the cast and out of it");

    let (mut w, mut host) = fixture();
    let mut setter = casting(Casting::new(933, 100, false), false);
    setter.charge_range_from_modifiers = true;
    host.charge_range = 250;
    setter.set_state(&mut w, &mut host, OWNER, states::CASTING);
    host.movement.as_mut().unwrap().charge_progress = MovementState::CHARGE_INACTIVE;
    setter.set_state(&mut w, &mut host, OWNER, states::STANDING);
    assert_eq!(charge(&host), 0, "a buff's charge range keeps the charge");
}

#[test]
fn a_cast_with_no_countdowns_fires_in_the_entry() {
    if no_tables() {
        return;
    }
    let (mut w, mut host) = fixture();
    let setter = casting(Casting::new(0, 0, false), true);
    host.effect = Some(Effect::Record);
    w.entities[0].state = states::STANDING;
    setter.set_state(&mut w, &mut host, OWNER, states::CASTING);
    let seen = format!("effect in {} route empty true", states::CASTING);
    assert_eq!(host.seen, vec![seen]);
    assert_eq!((w.entities[0].state, host.gates), (states::STANDING, 1));

    let (mut w, mut host) = fixture();
    let setter = casting(Casting::with_state_duration(0, 0, false, 500), true);
    host.effect = Some(Effect::FollowUp);
    w.entities[0].state = states::STANDING;
    setter.set_state(&mut w, &mut host, OWNER, states::CASTING);
    assert_eq!(w.entities[0].state, states::ABILITY_FOLLOW_UP);
    assert_eq!(host.timers.ability_countdown, 10);
    assert_eq!(
        host.gates, 2,
        "the follow-up change's gate and the cast's own"
    );
}

#[test]
fn casts_hooks_and_other_entities_are_refused() {
    if no_tables() {
        return;
    }
    let (mut w, mut host) = fixture();
    let message = refusal(|| plain().set_state(&mut w, &mut host, OWNER, states::CASTING));
    assert!(message.contains("without an ability"));
    let (mut w, mut host) = fixture();
    let setter = casting(Casting::new(0, 0, false), false);
    let message = refusal(|| setter.set_state(&mut w, &mut host, OWNER, states::CASTING));
    assert!(message.contains("casts with no cast time and no trigger delay"));
    let (mut w, mut host) = fixture();
    let disabled = states::COMPONENTS_DISABLED;
    let message = refusal(|| plain().set_state(&mut w, &mut host, OWNER, disabled));
    assert!(message.contains("hook's state"));
    let (mut w, mut host) = fixture();
    let name = "other".to_string();
    let other = w.push(GridEntity {
        name,
        ..GridEntity::default()
    });
    let message = refusal(|| plain().set_state(&mut w, &mut host, other, states::ATTACKING));
    assert!(message.contains("owner") && message.contains("other"));
}

#[test]
fn entering_moving_prepares_a_route_only_over_a_reference() {
    if no_tables() {
        return;
    }
    let (mut w, mut host) = fixture();
    w.entities[0].state = states::ATTACKING;
    host.movement.as_mut().unwrap().route.clear();
    host.reference = Some(ReferencePoint { x: 3500, y: 25500 });
    plain().set_state(&mut w, &mut host, OWNER, states::MOVING);
    assert_eq!(w.entities[0].state, states::MOVING);
    assert_eq!(host.answers.searches.len(), 1);
    assert_eq!(route(&host).size(), 3);
    assert_eq!(route(&host).get(0), 50 * WIDTH + 7);

    let (mut w, mut host) = fixture();
    w.entities[0].state = states::STANDING;
    host.movement.as_mut().unwrap().route.clear();
    plain().set_state(&mut w, &mut host, OWNER, states::MOVING);
    assert!(host.answers.searches.is_empty() && route(&host).is_empty());

    let (mut w, mut host) = fixture();
    plain().set_state(&mut w, &mut host, OWNER, states::MOVING);
    let untouched = route(&host).size() == 3 && host.answers.searches.is_empty();
    assert!(untouched, "the same state is a no-op");
}

#[test]
fn the_deploy_countdown_guards_the_state_and_leaving_deploying_clears_it() {
    if no_tables() {
        return;
    }
    let (mut w, mut host) = fixture();
    (w.entities[0].state, w.entities[0].deploy_countdown) = (states::DEPLOYING, 500);
    let mut setter = plain();
    for state in [states::ATTACKING, states::MOVING] {
        setter.set_state(&mut w, &mut host, OWNER, state);
        assert_eq!(w.entities[0].state, states::DEPLOYING);
    }
    assert_eq!(route(&host).size(), 3);
    setter.following = true;
    setter.set_state(&mut w, &mut host, OWNER, states::FOLLOWING_REMOVED);
    assert_eq!(w.entities[0].state, states::FOLLOWING_REMOVED);

    let (mut w, mut host) = fixture();
    w.entities[0].state = states::DEPLOYING;
    plain().set_state(&mut w, &mut host, OWNER, states::MOVING);
    let e = &w.entities[0];
    assert_eq!((e.state, e.deploy_countdown), (states::MOVING, 0));
}

#[test]
fn a_unit_without_components_only_stores_the_state() {
    if no_tables() {
        return;
    }
    let (mut w, mut host) = fixture();
    let (movement, targeting) = (host.movement.take(), host.targeting.take());
    let setter = plain();
    let mut bare = setter.with_host(&mut host);
    bare.set_state(&mut w, OWNER, states::ATTACKING);
    bare.set_state(&mut w, OWNER, states::MOVING);
    assert_eq!(w.entities[0].state, states::MOVING);
    assert_eq!(movement.unwrap().route.size(), 3);
    assert_eq!(targeting.unwrap().target_lost_timer_ms, 150);
}
