//! A taunt's run on its owner: the arming onto the forced object, each step's reach and falloff,
//! the re-taunt, the end as the forced object leaves, and the step report.
//! Split: taunt_run/steps.rs holds the unit side (the unit step, the hooks, the tests and
//! the calls' helpers).

mod steps;

use crate::battle::action::action_holder as ah;
use crate::battle::action::action_instance::{ActionInstance, finish_base};
use crate::battle::action::action_run::Run;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::action::taunt::Taunt;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::{character_entity, world_entity};
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::target::reference_validator::MODE_TAKE;

const STEP_MS: i32 = 50;

#[derive(Clone, Debug, Default)]
pub struct TauntRun {
    /// The Taunt action.
    pub taunt: ActionRef,
    pub owner: EntityRef,
    pub forced: Option<EntityRef>,
    pub duration_ms: i32,
    pub falloff_ms: i32,
    /// Gotcha: `start()` runs before the instance is listed, so a finish then lands
    /// here; the caller copies it onto the instance before listing it.
    pub finished_before_listing: bool,
}

impl TauntRun {
    pub fn new(taunt: ActionRef, owner: EntityRef, forced: Option<EntityRef>) -> Self {
        TauntRun {
            taunt,
            owner,
            forced,
            duration_ms: 0,
            falloff_ms: 0,
            finished_before_listing: false,
        }
    }

    /// `new TauntRun(action, owner, onto)` then `run.start()`, as an instance not yet listed, its
    /// finish before listing copied onto the instance.
    pub fn started(w: &mut BattleWorld, action: ActionRef, owner: EntityRef, onto: EntityRef) -> ActionInstance {
        let mut run = TauntRun::new(action, owner, Some(onto));
        let mut instance = ActionInstance::new(w, action, Run::None);
        run.start(w, owner, instance.serial);
        instance.finished |= run.finished_before_listing;
        instance.run = Run::TauntRun(Box::new(run));
        instance
    }

    /// The run's Taunt, cloned out so it can be read across calls that take `w`.
    fn row(&self, w: &BattleWorld) -> Taunt {
        let tree = w.tree(self.taunt.tree);
        let Action::Taunt(t) = tree.get(tree.resolve(self.taunt.id)) else {
            panic!("a Taunt action");
        };
        t.clone()
    }

    /// `isFinished()`, on the listed instance or, before listing, on this run.
    fn is_finished(&self, w: &BattleWorld, holder: EntityRef, serial: u32) -> bool {
        match ah::holder(w, holder).and_then(|h| h.instance(serial)) {
            Some(instance) => instance.finished,
            None => self.finished_before_listing,
        }
    }

    /// `finish()`, on the listed instance or, before listing, on this run.
    fn finish(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if ah::holder(w, holder).and_then(|h| h.instance(serial)).is_some() {
            finish_base(w, holder, serial);
        } else {
            self.finished_before_listing = true;
        }
    }

    pub fn start(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        self.falloff_ms = self.row(w).falloff_delay_ms;
        self.arm(w, holder, serial);
    }

    pub fn arm(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let mut calls = Vec::new();
        let taunt = self.row(w);
        if taunt.resets_on_distance && !self.reach(w) {
            self.end(w, holder, serial, &mut calls);
            self.report(w, &calls);
            return;
        }
        let owner = self.owner;
        let forced = self.forced.expect("a forced object to arm onto");
        let row = w.we(owner).data.clone();
        let building = w.we(forced).target_view.building(w);
        // The forced object's layer is asked now, from its tag word and its height; one in the air
        // only because FORCE_IS_AIR holds it there, as a ground unit an uppercut or a knock lifted, is
        // judged by the ground rule.
        let flies = world_entity::layer_air(w, forced) && (w.we(forced).view.flags & w.force_is_air()) == 0;
        let able = if flies { row.attacks_air } else { row.attacks_ground || !row.attacks_air };
        let valid = able && !(if building { row.target_only_troops } else { row.target_only_buildings });
        // A building object puts the reach test in front of the forced reference; so does a rider
        // owner.
        let recheck = building || self.rider(w);
        let crown = w.we(owner).target_view.crown_tower(w);
        if crown && world_entity::selection_validate(w, owner, Some(forced), MODE_TAKE) {
            self.duration_ms = taunt.crown_tower_duration_ms;
            if self.reach(w) {
                self.force(w, false, &mut calls);
            }
            self.buff(w, taunt.crown_tower_buff.as_deref(), &mut calls);
        } else if valid {
            self.duration_ms = taunt.valid_duration_ms;
            if (!recheck || self.reach(w))
                && w.we(owner).view.state != grid_entity_state::DASHING
                && w.we(owner).targeting.dash_windup_ms <= 0
            {
                self.force(w, true, &mut calls);
            }
            self.buff(w, taunt.valid_target_buff.as_deref(), &mut calls);
        } else if taunt.invalid_target_buff.is_some() {
            self.duration_ms = taunt.invalid_duration_ms;
            if !recheck || self.reach(w) {
                self.force(w, true, &mut calls);
            }
            self.buff(w, taunt.invalid_target_buff.as_deref(), &mut calls);
        }
        if self.duration_ms == 0 {
            self.end(w, holder, serial, &mut calls);
        }
        self.report(w, &calls);
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let owner = self.owner;
        let taunt = self.row(w);
        let state = w.we(owner).view.state;
        let unit = !w.we(owner).target_view.building(w);
        let mut calls = Vec::new();
        // The owner's own underground test lets it go before anything else: a unit tunnelling to its
        // placement, or routing across to where its ability sent it (a Mighty Miner switching lanes)
        // unless its row keeps it visible there. WorldEntity.underground() is false; only a
        // character overrides it.
        let underground = w.as_ch(owner).is_some() && character_entity::underground(w, owner);
        if underground || state == grid_entity_state::SPAWN_PATHFIND {
            self.drop(w, holder, serial, &mut calls);
            self.report(w, &calls);
            return;
        }
        if unit && state == grid_entity_state::INGAME_PATHFIND {
            crate::refuse!(
                "{} steps on {} while it routes across visible, which is not modelled",
                taunt.row.name,
                w.we(owner).name()
            );
        }
        self.duration_ms -= STEP_MS;
        if self.duration_ms <= 0 {
            if taunt.reset_on_expiration {
                self.falloff_ms -= STEP_MS;
                if self.falloff_ms <= 0 {
                    self.remaining(w, 0, &mut calls);
                    if state != grid_entity_state::ATTACKING {
                        self.remaining(w, 0, &mut calls);
                        world_entity::taunt_drop(w, owner, true);
                        calls.push("set_target null 0 1 0".to_owned());
                    }
                }
            }
            self.end(w, holder, serial, &mut calls);
            self.report(w, &calls);
            return;
        }
        let Some(forced) = self.forced.filter(|&f| w.we(f).target_view.alive(w)) else {
            self.drop(w, holder, serial, &mut calls);
            self.report(w, &calls);
            return;
        };
        // A captured forced object stops being the owner's reference before the step asks which kind
        // of owner it is: a unit's too, whether its targeting component is on or off, as for a troop
        // taunted while it deploys and whose forced object is then captured.
        if self.captured(w) && self.referenced(w) {
            self.remaining(w, 0, &mut calls);
            world_entity::taunt_drop(w, owner, false);
            calls.push("set_target null 0 0 0".to_owned());
        }
        if unit && !self.rider(w) {
            self.step_unit(w, holder, serial, &mut calls);
            self.close_step(w, holder, serial, &mut calls);
            return;
        }
        if self.reach(w) {
            // A captured object is not forced again: the step above gave it up, and it stays given up
            // while the capture holds it.
            if taunt.allow_building_retargeting && !self.captured(w) {
                world_entity::taunt_reference(w, owner, forced, true);
                calls.push(format!("set_target {} 0 0 1", w.we(forced).name()));
                w.we_mut(owner).raise_lock_target();
                calls.push("raise LOCK_TARGET".to_owned());
            }
            if taunt.resets_on_distance {
                self.falloff_ms = taunt.falloff_delay_ms;
            }
        } else {
            if taunt.resets_on_distance {
                self.falloff_ms -= STEP_MS;
                if self.falloff_ms <= 0 {
                    self.drop(w, holder, serial, &mut calls);
                }
            }
            if taunt.allow_building_retargeting && self.referenced(w) {
                self.remaining(w, 0, &mut calls);
                world_entity::taunt_drop(w, owner, false);
                calls.push("set_target null 0 0 0".to_owned());
            }
        }
        self.close_step(w, holder, serial, &mut calls);
    }
}
