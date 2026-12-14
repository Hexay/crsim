//! A cannon barrage's run on its character: the barrage-started event as it is made and the bombs
//! each step drops.

use crate::battle::action::action_instance::finish_base;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

const TILE: i32 = 500;

#[derive(Clone, Debug, Default)]
pub struct CannonBarrageRun {
    /// The CannonBarrage action.
    pub row: ActionRef,
    pub unit: EntityRef,
}

impl CannonBarrageRun {
    pub fn new(w: &mut BattleWorld, row: ActionRef, unit: EntityRef, phase: i32) -> Self {
        let tree = w.tree(row.tree);
        let name = tree.get(row.id).name().to_owned();
        let id = w.base_id(unit);
        w.events.barrage_started(w.tick, id, &name, phase);
        CannonBarrageRun { row, unit }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let tree = w.tree(self.row.tree);
        let Action::CannonBarrage(row) = tree.get(self.row.id) else {
            panic!("a CannonBarrage action");
        };
        let name = &row.row.name;
        let mut made = Vec::new();
        for i in 0..row.area_effects.len() {
            let x = row.absolute_horizontal_offsets[i] * TILE;
            let mut v = row.vertical_offsets[i] * TILE;
            let side = w.we(self.unit).side();
            // Gotcha: 2v2 sides 2/3 aim by team, not by raw side.
            let side = if (2..=3).contains(&side) { side & 1 } else { side };
            if side != 0 {
                v = -v;
            }
            let y = v + w.we(self.unit).view.y;
            if (x | y) < 0 {
                crate::refuse!(
                    "{name} places a bomb off the arena, which ends the barrage, not modelled"
                );
            }
            let area = w.barrage_area_effect(self.unit, &row.area_effects[i], x, y);
            made.push(w.base_id(area));
        }
        finish_base(w, holder, serial);
        let id = w.base_id(self.unit);
        w.events.barrage_stepped(w.tick, id, name, &made);
    }
}
