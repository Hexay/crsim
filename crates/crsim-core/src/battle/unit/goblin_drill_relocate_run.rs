//! The evolved Goblin Drill's relocation: the hide at each hit-point threshold, the move along the
//! ring around an enemy princess tower and the reappear.
use crate::battle::action::action_holder::{self as ah, OWN_DELAY};
use crate::battle::action::action_instance::action;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::action::goblin_drill_evo_relocate::GoblinDrillEvoRelocate;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;

pub const HALF_TILE: i32 = 500;
const STEP_MS: i32 = 50;
const MOVE_AT_MS: i32 = 100;
const RING: [[i32; 2]; 20] = [
    [-5, 5],
    [-5, 3],
    [-5, 1],
    [-5, -1],
    [-5, -3],
    [-5, -5],
    [-3, -5],
    [-1, -5],
    [1, -5],
    [3, -5],
    [5, -5],
    [5, -3],
    [5, -1],
    [5, 1],
    [5, 3],
    [5, 5],
    [3, 5],
    [1, 5],
    [-1, 5],
    [-3, 5],
];
const STEP_X: [i32; 20] = [
    0, 0, 0, 0, 0, 2, 2, 2, 2, 2, 0, 0, 0, 0, 0, -2, -2, -2, -2, -2,
];
const STEP_Y: [i32; 20] = [
    -2, -2, -2, -2, -2, 0, 0, 0, 0, 0, 2, 2, 2, 2, 2, 0, 0, 0, 0, 0,
];
const LAST: i32 = RING.len() as i32 - 1;

/// `columns` is the instance's action's (`GoblinDrillEvoRelocate`'s columns).
#[derive(Clone, Debug, Default)]
pub struct GoblinDrillRelocateRun {
    /// The CharacterEntity the run is on.
    pub unit: EntityRef,
    /// Starts at 1 (the constructor sets it).
    pub phase: i32,
    pub timer_ms: i32,
    pub x: i32,
    pub y: i32,
    pub index: i32,
    pub backward: bool,
    pub moving: bool,
}

/// The run's GoblinDrillEvoRelocate, read across calls that take `w`.
fn with_row<R>(w: &BattleWorld, row: ActionRef, f: impl FnOnce(&GoblinDrillEvoRelocate) -> R) -> R {
    let tree = w.tree(row.tree);
    let Action::GoblinDrillEvoRelocate(r) = tree.get(tree.resolve(row.id)) else {
        panic!("a GoblinDrillEvoRelocate action");
    };
    f(r)
}

impl GoblinDrillRelocateRun {
    pub fn new(w: &mut BattleWorld, row: ActionRef, unit: EntityRef, holder: EntityRef) -> Self {
        let mut run = GoblinDrillRelocateRun {
            unit,
            phase: 1,
            ..Default::default()
        };
        if let Some(first) = with_row(w, row, |r| r.columns.first_appear_action) {
            ah::schedule_caused(w, holder, row.sibling(first), OWN_DELAY, false, Some(holder));
        }
        let view = &w.we(unit).view;
        run.x = view.x / HALF_TILE;
        run.y = view.y / HALF_TILE;
        let enemy = 1 - (w.we(unit).side() & 1);
        let towers = w.princess_towers(enemy);
        run.index = run.ring_index(w, &towers, run.x, run.y);
        // On no ring point: no direction is chosen, and each hide comes up on the point itself.
        if run.index >= 0 {
            let king = w.king_tower(enemy);
            run.backward = run.backward(w, row, king);
        }
        run
    }

    pub fn ring_index(&self, w: &BattleWorld, towers: &[EntityRef], x: i32, y: i32) -> i32 {
        for &tower in towers {
            let tx = w.we(tower).view.x / HALF_TILE;
            let ty = w.we(tower).view.y / HALF_TILE;
            for (i, point) in RING.iter().enumerate() {
                if tx + point[0] == x && ty + point[1] == y {
                    return i as i32;
                }
            }
        }
        // On no listed tower's ring, a destroyed tower's included once it has left the list.
        -1
    }

    pub fn backward(&self, w: &BattleWorld, row: ActionRef, king: Option<EntityRef>) -> bool {
        let (distance_based, steps_to_move, name) = with_row(w, row, |r| {
            (r.columns.distance_based, r.columns.steps_to_move, r.row.name.clone())
        });
        if !distance_based {
            crate::refuse!(
                "{} chooses its direction by the arena's quarter, which is not modelled",
                name
            );
        }
        let Some(king) = king else {
            crate::refuse!(
                "{} chooses its direction with no enemy king, which is not modelled",
                name
            );
        };
        let kx = w.we(king).view.x / HALF_TILE;
        let ky = w.we(king).view.y / HALF_TILE;
        let mut fx = self.x;
        let mut fy = self.y;
        let mut fi = self.index;
        let mut bx = self.x;
        let mut by = self.y;
        let mut bi = self.index;
        for _ in 0..steps_to_move {
            fx += STEP_X[fi as usize];
            fy += STEP_Y[fi as usize];
            fi = if fi > LAST - 1 { fi - LAST } else { fi + 1 };
            bi = if bi < 1 { LAST } else { bi - 1 };
            bx -= STEP_X[bi as usize];
            by -= STEP_Y[bi as usize];
        }
        let forward = 0.max(squared(fx - kx, fy - ky));
        squared(bx - kx, by - ky) > forward
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let row = action(w, holder, serial);
        let unit = self.unit;
        if self.phase > 0 && (self.phase & 1) == 1 {
            let hp = w.we(unit).hit_points.as_ref().expect("a unit with hit points");
            let (points, maximum) = (hp.hit_points, hp.maximum);
            let share = points * 100 / maximum;
            let threshold = self.threshold_of(w, row, (self.phase - 1) / 2);
            if share > threshold {
                // Still above it, but the damage on its way would take it there: untargetable a tick.
                let left = (points - w.we(unit).view.pending_damage_amount) * 100 / maximum;
                if left <= threshold {
                    w.ch_mut(unit).start_spawn_immunity();
                }
                return;
            }
            self.phase += 1;
            self.timer_ms = 0;
        }
        let hidden = w.we(unit).view.state == grid_entity_state::WAITING_TO_DEPLOY
            || character_entity::hidden(w, unit);
        if hidden {
            self.timer_ms -= STEP_MS;
            let view = &mut w.we_mut(unit).view;
            view.pending_flags |= view.flag_bits.no_summon();
            if self.moving && self.timer_ms <= MOVE_AT_MS {
                // One position write, the height set to 0, which a standing building already has.
                if w.we(unit).view.z != 0 {
                    let name = with_row(w, row, |r| r.row.name.clone());
                    crate::refuse!(
                        "{} moves {} off the ground, which is not modelled",
                        name,
                        w.we(unit).name()
                    );
                }
                let (x, y) = (self.x * HALF_TILE, self.y * HALF_TILE);
                w.ch_mut(unit).warp_to(x, y);
                self.moving = false;
            }
            if self.timer_ms > 0 {
                return;
            }
            self.phase += 1;
            let reappear = (self.phase - 2) / 2;
            let action = with_row(w, row, |r| {
                usize::try_from(reappear).ok().and_then(|i| r.columns.reappear_actions.get(i).copied())
            });
            if let Some(a) = action {
                ah::schedule_caused(w, holder, row.sibling(a), OWN_DELAY, false, Some(holder));
            }
            character_entity::request_state(w, unit, grid_entity_state::DEPLOYING);
            return;
        }
        if self.timer_ms != 0 {
            return;
        }
        character_entity::request_state(w, unit, grid_entity_state::SPAWN_PATHFIND);
        w.ch_mut(unit).start_spawn_immunity();
        // A deploy countdown still running refuses the state: the hide waits for the next update.
        if w.we(unit).view.state != grid_entity_state::SPAWN_PATHFIND {
            return;
        }
        let (hide_time_ms, steps_to_move) =
            with_row(w, row, |r| (r.columns.hide_time_ms, r.columns.steps_to_move));
        self.timer_ms = hide_time_ms;
        let hide = (self.phase - 1) / 2;
        let action = with_row(w, row, |r| {
            usize::try_from(hide).ok().and_then(|i| r.columns.hide_actions.get(i).copied())
        });
        if let Some(a) = action {
            ah::schedule_caused(w, holder, row.sibling(a), OWN_DELAY, false, Some(holder));
        }
        // On no ring point the point stays where it is; the move is made all the same.
        if self.index >= 0 {
            for _ in 0..steps_to_move {
                if self.backward {
                    // Backward: to the previous index first, then back over that index's step.
                    self.index = if self.index < 1 { LAST } else { self.index - 1 };
                    self.x -= STEP_X[self.index as usize];
                    self.y -= STEP_Y[self.index as usize];
                } else {
                    self.x += STEP_X[self.index as usize];
                    self.y += STEP_Y[self.index as usize];
                    self.index = if self.index > LAST - 1 { self.index - LAST } else { self.index + 1 };
                }
            }
        }
        self.moving = true;
    }

    pub fn threshold_of(&self, w: &BattleWorld, row: ActionRef, at: i32) -> i32 {
        with_row(w, row, |r| {
            let thresholds = &r.columns.hide_hp_thresholds;
            if at < thresholds.len() as i32 { thresholds[at as usize] } else { -1 }
        })
    }
}

fn squared(dx: i32, dy: i32) -> i32 {
    dx * dx + dy * dy
}
