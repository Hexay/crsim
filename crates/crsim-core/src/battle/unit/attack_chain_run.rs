//! An attack chain's run on its character: the pick of each link, the move onto it, the reach,
//! the wait, the end and the finish with its action.
//! Split: attack_chain_run/links.rs holds removeBuff..schedule.

mod links;

use crate::battle::action::action_instance;
use crate::battle::action::action_owner::{self, name_of};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::attack_chain::{AttackChainColumns, RANKED};
use crate::battle::action::battle_action::{Action, ActionTree};
use crate::battle::action::run_on_resolved_objects;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_component as buffs;
use crate::battle::unit::character_entity::{self, MOVEMENT_SLOT};
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::target::reference_validator::MODE_TAKE;
use crate::pathfinding::target::target_view::TargetViews;

const STEP_MS: i32 = 50;
const HELD_MS: i32 = 99999;
const WAITING: i32 = 0;
const MOVING: i32 = 1;

#[derive(Clone, Debug, Default)]
pub struct AttackChainRun {
    /// The AttackChain action; the run's `columns` are its `columns`, read through it.
    pub chain: ActionRef,
    pub unit: EntityRef,
    pub holder: EntityRef,
    pub phase: i32,
    pub links: i32,
    pub reached: Vec<i32>,
    pub elapsed_ms: i32,
    pub buff_on: bool,
}

fn columns(tree: &ActionTree, chain: ActionRef) -> &AttackChainColumns {
    match tree.get(chain.id) {
        Action::AttackChain(a) => &a.columns,
        _ => unreachable!("an AttackChainRun's action is an AttackChain"),
    }
}

impl AttackChainRun {
    pub fn new(chain: ActionRef, unit: EntityRef, holder: EntityRef) -> Self {
        AttackChainRun {
            chain,
            unit,
            holder,
            phase: WAITING,
            links: 0,
            reached: Vec::new(),
            elapsed_ms: 0,
            buff_on: false,
        }
    }

    pub fn start_listed(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let tree = w.tree(self.chain.tree);
        let c = columns(&tree, self.chain);
        if c.resolver.is_empty() || c.chain_count <= 0 {
            self.end(w, holder, serial);
            return;
        }
        if let Some(first) = self.pick(w) {
            self.begin(w, first);
        }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if action_instance::listed(w, holder, serial).finished {
            return;
        }
        let tree = w.tree(self.chain.tree);
        let c = columns(&tree, self.chain);
        let current = if self.active_targeting(w) { w.ch(self.unit).entity.targeting.reference } else { None };
        self.elapsed_ms += STEP_MS;
        if let Some(complete_if) = &c.chain_complete_if
            && complete_if.get_as_int(w) != 0
        {
            self.schedule(w, c.on_chain_complete.as_deref());
            self.end(w, holder, serial);
            return;
        }
        if c.max_duration_ms >= 1 && self.elapsed_ms >= c.max_duration_ms {
            self.end(w, holder, serial);
            return;
        }
        if c.pause_if_attack_speed_zero && w.ch(self.unit).entity.buffs.hit_speed(100) == 0 {
            return;
        }
        if self.phase == WAITING {
            if let Some(next) = self.pick(w) {
                self.begin(w, next);
                return;
            }
            if c.stop_movement_when_at_target && self.reaches(w, current) {
                let view = &mut w.ch_mut(self.unit).entity.view;
                view.pending_flags |= view.flag_bits.no_move_allow_attract();
            }
            return;
        }
        let Some(current) = current else {
            self.next_link(w, holder, serial);
            return;
        };
        if w.grid(current).alive {
            if self.reaches(w, Some(current)) {
                self.reach(w, holder, serial);
            }
            return;
        }
        self.reached.push(w.grid(current).id);
        self.schedule(w, c.on_target_died.as_deref());
        self.next_link(w, holder, serial);
    }

    pub fn finish(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if action_instance::listed(w, holder, serial).finished {
            return;
        }
        action_instance::finish_base(w, holder, serial);
        let tree = w.tree(self.chain.tree);
        self.schedule(w, columns(&tree, self.chain).on_finished_action.as_deref());
    }

    fn pick(&mut self, w: &mut BattleWorld) -> Option<EntityRef> {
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
        let validates = self.active_targeting(w);
        for candidate in ranked {
            let id = candidate.id(w);
            if self.reached.contains(&id) {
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

    fn begin(&mut self, w: &mut BattleWorld, onto: EntityRef) {
        if !self.active_targeting(w) {
            return;
        }
        character_entity::switch_component(w, self.unit, MOVEMENT_SLOT, true);
        w.ch_mut(self.unit).entity.targeting.retarget_cooldown_ms = HELD_MS;
        self.set_reference(w, Some(onto), false);
        self.phase = MOVING;
        let tree = w.tree(self.chain.tree);
        let c = columns(&tree, self.chain);
        if !self.buff_on
            && let Some(buff) = &c.chain_phase_buff
        {
            let data = w.buff_data(buff);
            let (level, side) = (w.ch(self.unit).entity.packed_level, w.ch(self.unit).entity.side());
            buffs::apply_with_parent(w, self.unit, data, HELD_MS, level, Some(self.unit), side, Some(self.unit));
            self.buff_on = true;
        }
        if self.links == 0 {
            self.schedule(w, c.on_chain_began.as_deref());
        }
    }

    fn reach(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if !self.active_targeting(w) {
            return;
        }
        let Some(reference) = w.ch(self.unit).entity.targeting.reference else {
            return;
        };
        let id = w.grid(reference).id;
        if self.reached.contains(&id) {
            return;
        }
        self.reached.push(id);
        if w.view(reference).alive(&*w) {
            let tree = w.tree(self.chain.tree);
            self.schedule(w, columns(&tree, self.chain).on_reach_target.as_deref());
        }
        self.next_link(w, holder, serial);
    }

    fn next_link(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let tree = w.tree(self.chain.tree);
        let c = columns(&tree, self.chain);
        let active = self.active_targeting(w);
        self.phase = MOVING;
        self.links += 1;
        if active && c.reset_target_after_reach {
            self.set_reference(w, None, false);
        }
        if self.links >= c.chain_count {
            self.schedule(w, c.on_chain_complete.as_deref());
            self.end(w, holder, serial);
            return;
        }
        if let Some(next) = self.pick(w) {
            if active {
                self.set_reference(w, Some(next), true);
            }
            character_entity::switch_component(w, self.unit, MOVEMENT_SLOT, true);
            return;
        }
        self.phase = WAITING;
        self.remove_buff(w);
        if active {
            self.set_reference(w, None, false);
            w.ch_mut(self.unit).entity.targeting.retarget_cooldown_ms = 0;
        }
    }

    fn end(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        self.remove_buff(w);
        w.ch_mut(self.unit).entity.targeting.retarget_cooldown_ms = 0;
        let tree = w.tree(self.chain.tree);
        if columns(&tree, self.chain).reset_target_after_reach {
            self.set_reference(w, None, false);
        }
        self.finish(w, holder, serial);
    }
}
