//! A dashing attack chain's run on its character: the pick, the dash onto it, the step and the
//! landing that completes the chain.

use crate::battle::action::action_instance;
use crate::battle::action::action_owner::{self, name_of};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::{Action, ActionTree};
use crate::battle::action::dashing_attack_chain::{DashingAttackChainColumns, RANKED};
use crate::battle::action::run_on_resolved_objects;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity::{self, TARGETING_SLOT};
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::target::reference_validator::MODE_TAKE;
use crate::pathfinding::target::target_view::TargetViews;
use crate::pathfinding::target::targeting_state::TargetingState;

pub const WAITING: i32 = 0;
pub const DASHING: i32 = 1;

#[derive(Clone, Debug, Default)]
pub struct DashingAttackChainRun {
    /// The DashingAttackChain action; the run's `columns` are its `columns`, read through it.
    pub chain: ActionRef,
    /// The CharacterEntity the run is on.
    pub unit: EntityRef,
    /// WAITING or DASHING.
    pub phase: i32,
    pub links: i32,
    pub hit: Vec<i32>,
    pub was_dashing: bool,
}

fn columns(tree: &ActionTree, chain: ActionRef) -> &DashingAttackChainColumns {
    match tree.get(chain.id) {
        Action::DashingAttackChain(a) => &a.columns,
        _ => unreachable!("a DashingAttackChainRun's action is a DashingAttackChain"),
    }
}

impl DashingAttackChainRun {
    pub fn new(_w: &mut BattleWorld, chain: ActionRef, unit: EntityRef) -> Self {
        DashingAttackChainRun { chain, unit, phase: WAITING, links: 0, hit: Vec::new(), was_dashing: false }
    }

    /// Gotcha: it runs before the run is listed, so
    /// `holder`/`serial` name no listed instance yet and are not read.
    pub fn start(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {
        if let Some(first) = self.pick(w) {
            self.begin(w, first);
            self.was_dashing = true;
        }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if action_instance::listed(w, holder, serial).finished {
            return;
        }
        let dashing = w.ch(self.unit).entity.view.state == grid_entity_state::DASHING;
        if self.phase == WAITING {
            if let Some(next) = self.pick(w) {
                self.begin(w, next);
            }
            self.was_dashing = dashing;
            return;
        }
        if dashing {
            // A reference that died while the character dashes at it is counted as hit.
            let reference = self.active_targeting(w).and_then(|t| t.reference);
            if let Some(reference) = reference
                && !w.view(reference).alive(&*w)
                && !self.hit.contains(&w.grid(reference).id)
            {
                self.hit.push(w.grid(reference).id);
            }
            self.was_dashing = true;
            return;
        }
        if self.was_dashing {
            self.landed(w, holder, serial);
        }
        self.was_dashing = false;
    }

    pub fn pick(&mut self, w: &mut BattleWorld) -> Option<EntityRef> {
        let tree = w.tree(self.chain.tree);
        let c = columns(&tree, self.chain);
        let host = action_owner::resolved_objects_host(w, self.unit, self.chain);
        let pool = match &c.cone {
            None => run_on_resolved_objects::host_candidates(w, host, self.chain, &c.filter),
            Some(cone) => {
                run_on_resolved_objects::host_candidates_in_cone(w, host, self.chain, &c.filter, cone)
            }
        };
        let name = name_of(w, self.chain);
        let ranked = run_on_resolved_objects::ranked(
            w,
            host,
            self.chain,
            &pool,
            &c.strategies,
            RANKED,
            &name,
            &c.resolver,
        );
        let validates = self.active_targeting(w).is_some();
        for candidate in ranked {
            let id = candidate.id(w);
            if self.hit.contains(&id) {
                continue;
            }
            let live = w.live_object(id);
            let Some(object) = live.filter(|&o| w.as_we(o).is_some()) else {
                continue;
            };
            if !w.we(object).target_view.alive(&*w) {
                continue;
            }
            if validates && !character_entity::selection_validate(w, self.unit, Some(object), MODE_TAKE) {
                continue;
            }
            return Some(object);
        }
        None
    }

    pub fn begin(&mut self, w: &mut BattleWorld, onto: EntityRef) {
        if self.active_targeting(w).is_none() {
            return;
        }
        character_entity::dash_onto(w, self.unit, onto);
        self.phase = DASHING;
    }

    pub fn landed(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if let Some(t) = self.active_targeting(w) {
            if let Some(reference) = t.reference {
                self.hit.push(w.grid(reference).id);
            }
            // The row makes one dash (its build refuses more), so the first landing completes it.
            self.links += 1;
        }
        character_entity::selection_set_reference(w, self.unit, None, false, false, false);
        action_instance::finish_base(w, holder, serial);
    }

    pub fn active_targeting<'w>(&self, w: &'w BattleWorld) -> Option<&'w TargetingState> {
        let c = w.ch(self.unit);
        c.entity.base.is_active(TARGETING_SLOT).then_some(&c.entity.targeting)
    }
}
