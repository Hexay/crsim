//! The hit application tests' attacker and its `RecordingQueries`: the hits it dealt, its buffs, its
//! launches and its attack actions, in order.

use crsim_core::pathfinding::grid_entities::{EntityRef, GridEntities};
use crsim_core::pathfinding::target::hit_application;
use crsim_core::pathfinding::target::hit_queries::{self, HitQueries};
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_state::TargetingState;

use super::World;
use super::forward::forward_target_views;

pub const DAMAGE: i32 = 202;
pub const CHARGED_DAMAGE: i32 = 783;

pub struct RecordingQueries {
    pub w: World,
    /// Target name, damage, hit id and direction per hit dealt.
    pub dealt: Vec<String>,
    pub forbidden: bool,
    pub hit_counter: i32,
    pub charge: i32,
    pub resets: i32,
    /// How many hits told the owner they were let through.
    pub allowed: i32,
    /// The targets the buff on damage was asked for; "none" for a hit on nothing.
    pub buffed: Vec<String>,
    pub order: Vec<String>,
}

forward_target_views!(RecordingQueries, w);

impl RecordingQueries {
    fn name(&self, hit: Option<EntityRef>) -> String {
        match hit {
            None => "none".to_string(),
            Some(hit) => self.w.grid(hit).name.clone(),
        }
    }
}

impl HitQueries for RecordingQueries {
    fn hit_allowed(&mut self) {
        self.allowed += 1;
    }

    fn damage(&self) -> i32 {
        DAMAGE
    }

    fn charge_progress(&self) -> i32 {
        self.charge
    }

    fn charged_damage(&self) -> i32 {
        CHARGED_DAMAGE
    }

    fn reset_charge(&mut self) {
        self.resets += 1;
    }

    fn attack_forbidden(&self) -> bool {
        self.forbidden
    }

    fn next_hit_id(&mut self) -> i32 {
        self.hit_counter += 1;
        self.hit_counter
    }

    fn deal_damage(&mut self, hit: EntityRef, damage: i32, hit_id: i32, dx: i32, dy: i32) {
        self.order.push("damage".to_string());
        let name = self.name(Some(hit));
        self.dealt
            .push(format!("{name} {damage} {hit_id} {dx} {dy}"));
    }

    fn buff_on_damage(&mut self, hit: Option<EntityRef>) {
        let name = self.name(hit);
        self.buffed.push(name);
        self.order.push("buff".to_string());
    }

    fn launch_projectiles(
        &mut self,
        _t: &mut TargetingState,
        _hit: Option<EntityRef>,
        _sequence_index: i32,
        _special: bool,
    ) {
        self.order.push("launch".to_string());
    }

    fn run_attack_action(&mut self, hit: Option<EntityRef>) {
        let name = self.name(hit);
        self.order.push(format!("attack action on {name}"));
    }
}

pub struct HitFixture {
    pub t: TargetingState,
    pub target: EntityRef,
    pub q: RecordingQueries,
}

pub fn set_up() -> HitFixture {
    let mut w = World::default();
    let owner = w.add(World::entity("owner", 0, 0, 0, 0, 0), None);
    let mut t = TargetingState::new(
        owner,
        TargetingConfig::for_unit(1200, 5500, 500, 1200, 700, true, false),
    );
    t.load_timer_ms = 150;
    let mut f = HitFixture {
        t,
        target: owner,
        q: RecordingQueries {
            w,
            dealt: Vec::new(),
            forbidden: false,
            hit_counter: 0,
            charge: hit_queries::NO_CHARGE,
            resets: 0,
            allowed: 0,
            buffed: Vec::new(),
            order: Vec::new(),
        },
    };
    f.target = f.target_at(2000);
    f.t.reference = Some(f.target);
    f
}

impl HitFixture {
    /// A target standing the given distance up the arena from the owner.
    pub fn target_at(&mut self, y: i32) -> EntityRef {
        self.q.w.add(
            World::entity("target", 0, 0, 0, y, 0),
            Some(TargetingConfig::for_unit(0, 0, 0, 0, 0, true, true)),
        )
    }

    /// `HitApplication.apply(t, target, queries)`.
    pub fn apply(&mut self, target: Option<EntityRef>) -> bool {
        hit_application::apply(&mut self.t, target, &mut self.q)
    }

    pub fn apply_at(&mut self, y: i32) -> bool {
        let target = self.target_at(y);
        self.apply(Some(target))
    }
}
