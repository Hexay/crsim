//! The direct hit: how a landed hit reaches its target, the two damages, the hit
//! id and the direction.

mod pathfinding_target_fixture;

use crsim_core::pathfinding::grid_entities::EntityRef;
use crsim_core::pathfinding::target::direct_hit::{crown_tower_damage, resolve};
use crsim_core::pathfinding::target::hit_queries::HitQueries;
use crsim_core::pathfinding::target::target_view::TargetViews;
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use pathfinding_target_fixture::World;
use pathfinding_target_fixture::forward::forward_target_views;

struct Queries {
    w: World,
    hit_counter: i32,
    dealt: Vec<String>,
    order: Vec<&'static str>,
}

forward_target_views!(Queries, w);

impl HitQueries for Queries {
    fn damage(&self) -> i32 {
        202
    }

    fn next_hit_id(&mut self) -> i32 {
        self.hit_counter += 1;
        self.hit_counter
    }

    fn deal_damage(&mut self, _hit: EntityRef, damage: i32, hit_id: i32, dx: i32, dy: i32) {
        self.dealt.push(format!("{damage} {hit_id} {dx} {dy}"));
        self.order.push("damage");
    }

    fn step_pushback(&mut self, _pushed: Option<EntityRef>) {
        self.order.push("pushback");
    }

    fn direct_hit_dealt(&mut self) {
        self.order.push("dealt");
    }
}

struct Fixture {
    t: TargetingState,
    target: EntityRef,
    q: Queries,
}

fn set_up() -> Fixture {
    let mut w = World::default();
    let owner = w.add(World::entity("owner", 0, 0, 1000, 1000, 0), None);
    let mut t = TargetingState::new(
        owner,
        TargetingConfig::for_unit(1200, 5500, 500, 1200, 700, true, false),
    );
    t.last_reference_x = 1000;
    t.last_reference_y = 3000;
    let target = w.add(
        World::entity("target", 0, 0, 1000, 3000, 0),
        Some(TargetingConfig::for_unit(0, 0, 0, 0, 0, true, true)),
    );
    Fixture {
        t,
        target,
        q: Queries {
            w,
            hit_counter: 0,
            dealt: Vec::new(),
            order: Vec::new(),
        },
    }
}

#[test]
fn an_ordinary_target_takes_the_plain_damage() {
    let mut f = set_up();
    resolve(&f.t, Some(f.target), 202, false, &mut f.q);
    assert_eq!(f.q.dealt, vec!["202 1 0 2000"]);
}

#[test]
fn the_step_pushback_comes_before_the_damage() {
    let mut f = set_up();
    resolve(&f.t, Some(f.target), 202, false, &mut f.q);
    assert_eq!(f.q.order, vec!["pushback", "damage", "dealt"]);
}

#[test]
fn a_crown_tower_takes_the_crown_tower_damage() {
    let mut f = set_up();
    f.t.config.crown_tower_damage_percent = -70;
    f.q.view_mut(f.target).crown_tower_target = true;
    resolve(&f.t, Some(f.target), 202, false, &mut f.q);
    assert_eq!(
        f.q.dealt,
        vec!["61 1 0 2000"],
        "30 percent of 202, rounded up"
    );
}

#[test]
fn an_ordinary_target_ignores_the_crown_tower_percentage() {
    let mut f = set_up();
    f.t.config.crown_tower_damage_percent = -70;
    resolve(&f.t, Some(f.target), 202, false, &mut f.q);
    assert_eq!(f.q.dealt, vec!["202 1 0 2000"]);
}

#[test]
fn a_cancelled_hit_touches_nothing() {
    let mut f = set_up();
    resolve(&f.t, Some(f.target), 202, true, &mut f.q);
    resolve(&f.t, None, 202, false, &mut f.q);
    assert!(f.q.dealt.is_empty());
    assert_eq!(
        f.q.next_hit_id(),
        3,
        "both hits took an id before they stopped"
    );
}

#[test]
fn the_crown_tower_rule_rounds_up() {
    assert_eq!(crown_tower_damage(0, 202), 202);
    assert_eq!(crown_tower_damage(-70, 202), 61);
    assert_eq!(crown_tower_damage(-100, 202), 0);
    assert_eq!(crown_tower_damage(-250, 202), 0, "floored at -100");
    assert_eq!(crown_tower_damage(50, 202), 303, "a raise is allowed too");
}
