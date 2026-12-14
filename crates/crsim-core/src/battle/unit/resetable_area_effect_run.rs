//! A resetable area effect's run on its character: the area made at the start, its restart on a
//! re-trigger, the end as it leaves and its cut life as the character leaves.

use crate::battle::action::action_holder;
use crate::battle::action::action_instance::{self, finish_base};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::action::spawn_resetable_area_effect::SpawnResetableAreaEffect;
use crate::battle::unit::area_effect_entity;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

pub const NONE: i32 = -1;

/// `row` is the instance's action (a SpawnResetableAreaEffect).
#[derive(Clone, Debug, Default)]
pub struct ResetableAreaEffectRun {
    /// The CharacterEntity the run is on.
    pub unit: EntityRef,
    /// The area effect's id, or NONE once it has left.
    pub area_effect_id: i32,
    pub area_effect_name: String,
}

fn row_of(w: &BattleWorld, row: ActionRef) -> SpawnResetableAreaEffect {
    let tree = w.tree(row.tree);
    let Action::SpawnResetableAreaEffect(spawn) = tree.get(row.id) else {
        panic!("a SpawnResetableAreaEffect action");
    };
    spawn.clone()
}

impl ResetableAreaEffectRun {
    pub fn new(
        w: &mut BattleWorld,
        row: ActionRef,
        unit: EntityRef,
        phase: i32,
        instigator: Option<EntityRef>,
    ) -> Self {
        let row = row_of(w, row);
        let (ux, uy, side) = {
            let e = w.we(unit);
            (e.view.x, e.view.y, e.side())
        };
        let x = ux + row.offset_x;
        let y = area_effect_entity::y_direction(side) * row.offset_y + uy;
        let area_effect = w.resetable_area_effect(unit, &row.area_effect, x, y);
        w.aoe_mut(area_effect).follow_with_offsets(row.offset_x, row.offset_y);
        let area_effect_id = w.base_id(area_effect);
        let area_effect_name = w.aoe(area_effect).name.clone().expect("a named area effect");
        let unit_id = w.base_id(unit);
        let instigator_id = instigator.map(|e| w.base_id(e));
        w.events.resetable_started(w.tick, unit_id, phase, instigator_id, area_effect_id, x, y);
        ResetableAreaEffectRun { unit, area_effect_id, area_effect_name }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if self.area_effect_id == NONE {
            finish_base(w, holder, serial);
            let id = w.base_id(self.unit);
            w.events.resetable_ended(w.tick, id, &self.area_effect_name);
        }
    }

    pub fn retrigger(
        &mut self,
        w: &mut BattleWorld,
        holder: EntityRef,
        _serial: u32,
        _instigator: Option<EntityRef>,
    ) {
        let mut countdown = None;
        if let Some(area_effect) = self.live(w).filter(|e| w.as_aoe(*e).is_some()) {
            let a = w.aoe_mut(area_effect);
            a.restart_life();
            countdown = Some(a.countdown);
        }
        let id = w.base_id(self.unit);
        let phase = action_holder::pass_phase(w, holder);
        w.events.resetable_retriggered(w.tick, id, phase, &self.area_effect_name, countdown);
    }

    pub fn object_left(
        &mut self,
        w: &mut BattleWorld,
        _holder: EntityRef,
        _serial: u32,
        left_id: i32,
    ) {
        if self.area_effect_id != NONE && left_id == self.area_effect_id {
            self.area_effect_id = NONE;
            let id = w.base_id(self.unit);
            w.events.resetable_left(w.tick, id, &self.area_effect_name);
        }
    }

    pub fn stop(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let action = action_instance::action(w, holder, serial);
        let row = row_of(w, action);
        let keep = row.stay_alive_after_parent_dies_ms;
        let live = self.live(w).filter(|e| w.as_aoe(*e).is_some());
        let Some(area_effect) = live.filter(|_| keep >= 0) else {
            return;
        };
        let a = w.aoe_mut(area_effect);
        let before = a.countdown;
        a.cut_life(keep.min(before));
        let after = a.countdown;
        let id = w.base_id(self.unit);
        w.events.resetable_released(w.tick, id, &self.area_effect_name, before, after);
    }

    pub fn live(&self, w: &BattleWorld) -> Option<EntityRef> {
        if self.area_effect_id == NONE {
            None
        } else {
            w.live_object(self.area_effect_id)
        }
    }
}
