// Native-derived.
//! Touchdown (libg 0xffeeb8, in STEP after the king-death wave): a moving character past the row beyond the
//! enemy dummy king scores; the field freezes, a wave from the scorer kills the rest, the purge clears the
//! field and a referee unfreezes it. The match ends at TargetTouchdowns, won on touchdowns.

mod referee;

pub use referee::{KIND_REFEREE, Referee};

use crate::battle::battle_entity::{IDS_PER_KIND, KIND_AREA_EFFECT, KIND_CHARACTER, KIND_PROJECTILE};
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::failure::Built;
use crate::battle::r#match::match_side::MatchSide;
use crate::battle::unit::world_entity::team;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::EntityRef;

use super::end::inside;
use super::{LadderMatch, LadderWorld};

/// The play gate's code while the field is frozen (libg 0x17; 0x16 while clearing, always frozen too).
pub const TOUCHDOWN_FROZEN: i32 = 0x17;
const STEP_MS: i32 = 50;
/// Rows past the enemy king's row that a unit with no target walks to (libg 0x100e9a8).
const GOAL_ROWS: i32 = 3;

#[derive(Clone, Debug)]
pub struct Touchdown {
    target: i32,
    touchdowns: [i32; 2],
    frozen: bool,
    frozen_ticks: i32,
    clear_ms: i32,
    wave_ms: i32,
    scorer: Option<EntityRef>,
    interval_ms: i32,
    appear_ms: i32,
    run_ms: i32,
    referees: Vec<Referee>,
    spawned_referees: i32,
}

impl Touchdown {
    pub fn touchdowns(&self, side: i32) -> i32 {
        self.touchdowns[side as usize]
    }

    pub fn is_frozen(&self) -> bool {
        self.frozen
    }

    pub fn scorer(&self) -> Option<EntityRef> {
        self.scorer
    }

    pub fn referees(&self) -> &[Referee] {
        &self.referees
    }

    fn spawn_referee(&mut self, x: i32, y: i32, appear_ms: i32, run_ms: i32) {
        self.referees.push(Referee::new(self.spawned_referees, x, y, appear_ms, run_ms));
        self.spawned_referees += 1;
    }
}

/// The row (packed with the unit's own column) a side's unit with no target walks to: past the enemy king's.
pub fn goal_row(side: i32, enemy_king_y: i32) -> i32 {
    let row = enemy_king_y / CELL_UNITS;
    if side == 0 { row + GOAL_ROWS } else { row - GOAL_ROWS }
}

fn kind(w: &impl LadderWorld, entity: EntityRef) -> i32 {
    w.entity_id(entity) / IDS_PER_KIND
}

fn is_king(w: &impl LadderWorld, entity: EntityRef) -> bool {
    matches!(w.tower_rows(entity), Some((true, _)))
}

fn touchdown_mut(w: &mut impl LadderWorld) -> &mut Touchdown {
    w.ladder_mut().touchdown.as_mut().expect("a Touchdown match")
}

impl LadderMatch {
    /// Under a row with TargetTouchdowns: the field frozen and the first referee on its initial delays (battle init 0x1001814).
    pub fn start_touchdown(&mut self, records: &BattleRecords, arena_width: i32) -> Built<()> {
        let target = records.game_mode_target_touchdowns(&self.game_mode)?;
        if target == 0 {
            return Ok(());
        }
        let mut touchdown = Touchdown {
            target,
            touchdowns: [0, 0],
            frozen: true,
            frozen_ticks: 0,
            clear_ms: 0,
            wave_ms: 0,
            scorer: None,
            interval_ms: records.global_number("TOUCHDOWN_INTERVAL_DURATION")?,
            appear_ms: records.global_number("TOUCHDOWN_REF_APPEAR_DELAY")?,
            run_ms: records.global_number("TOUCHDOWN_REF_RUN_DELAY")?,
            referees: Vec::new(),
            spawned_referees: 0,
        };
        let appear = records.global_number("TOUCHDOWN_REF_APPEAR_DELAY_INITIAL")?;
        let run = records.global_number("TOUCHDOWN_REF_RUN_DELAY_INITIAL")?;
        touchdown.spawn_referee(arena_width / 2, self.arena_length / 2, appear, run);
        self.touchdown = Some(touchdown);
        Ok(())
    }

    pub fn touchdown(&self) -> Option<&Touchdown> {
        self.touchdown.as_ref()
    }

    /// The tick the timeline runs at: Touchdown's clock stops while the field is frozen.
    pub(super) fn clock_tick(&self, tick: i32) -> i32 {
        self.touchdown.as_ref().map_or(tick, |t| tick - t.frozen_ticks)
    }

    /// The touchdown pass: the frozen count, the clearing, else a score.
    pub(super) fn touchdown_pass(w: &mut impl LadderWorld) {
        let Some(t) = w.ladder_mut().touchdown.as_mut() else {
            return;
        };
        if t.frozen {
            t.frozen_ticks += 1;
        }
        if t.clear_ms > 0 {
            Self::clearing_step(w);
        }
        let t = touchdown_mut(w);
        if t.frozen || t.clear_ms >= 1 {
            return;
        }
        // One score a tick: the scorer freezes the field, which every later crosser's score checks.
        for entity in w.live() {
            if kind(w, entity) == KIND_CHARACTER && w.moves(entity) && Self::crossed(w, entity) {
                Self::score(w, entity);
                return;
            }
        }
    }

    /// libg 0xfff9f8: side 0 past the enemy king's row, side 1 short of it, in whole cells.
    fn crossed(w: &mut impl LadderWorld, entity: EntityRef) -> bool {
        let side = team(w.side(entity));
        let enemy = Self::king(w, side ^ 1);
        let king_row = w.position(enemy).1 / CELL_UNITS;
        let row = w.position(entity).1 / CELL_UNITS;
        if side == 0 { row > king_row } else { row < king_row }
    }

    /// libg 0xfffb24.
    fn score(w: &mut impl LadderWorld, scorer: EntityRef) {
        if Self::decided(w) {
            return;
        }
        let side = team(w.side(scorer)) as usize;
        let t = touchdown_mut(w);
        t.touchdowns[side] += 1;
        t.wave_ms = 0;
        t.scorer = Some(scorer);
        for entity in w.live() {
            if kind(w, entity) == KIND_AREA_EFFECT {
                w.expire_area_effect(entity);
            }
        }
        if !Self::decided(w) {
            let m = w.ladder_mut();
            let starting = m.timeline.row().starting_elixir;
            for match_side in &mut m.sides {
                match_side.elixir = starting * MatchSide::SCALE;
                match_side.hand.cooldown_ms = 0;
            }
        }
        let t = touchdown_mut(w);
        t.frozen = true;
        t.clear_ms = t.interval_ms;
        for entity in w.live() {
            if kind(w, entity) == KIND_CHARACTER {
                w.stop_moving(entity);
            }
        }
    }

    /// One clearing tick (T+1..T+40): the wave from the scorer; at its end the scorer and the field go, a referee comes.
    fn clearing_step(w: &mut impl LadderWorld) {
        let scorer = touchdown_mut(w).scorer.filter(|&s| w.is_listed(s));
        let (x, y) = scorer.map_or((0, 0), |s| w.position(s));
        Self::touchdown_wave(w, x, y);
        let t = touchdown_mut(w);
        t.clear_ms -= STEP_MS;
        if t.clear_ms > 0 {
            return;
        }
        t.scorer = None;
        if let Some(scorer) = scorer {
            w.clearing_removal(scorer);
        }
        if Self::decided(w) {
            return;
        }
        for entity in w.live().into_iter().rev() {
            let purged = [KIND_CHARACTER, KIND_AREA_EFFECT, KIND_PROJECTILE].contains(&kind(w, entity));
            if purged && !is_king(w, entity) {
                w.clearing_removal(entity);
            }
        }
        let (x, y) = (w.arena_width() / 2, w.ladder().arena_length / 2);
        let t = touchdown_mut(w);
        let (appear, run) = (t.appear_ms, t.run_ms);
        t.spawn_referee(x, y, appear, run);
    }

    /// libg 0xfff4a4 unpurged: a kill of everything alive with hit points inside the growing circle, but kings and the scorer.
    fn touchdown_wave(w: &mut impl LadderWorld, x: i32, y: i32) {
        let t = touchdown_mut(w);
        t.wave_ms += STEP_MS;
        let (wave, interval, scorer) = (t.wave_ms, t.interval_ms, t.scorer);
        let radius = w.ladder().arena_length * wave.min(interval) / interval;
        for entity in w.live() {
            if !w.is_world_entity(entity) || is_king(w, entity) || Some(entity) == scorer {
                continue;
            }
            let (px, py) = w.position(entity);
            if w.hit_points(entity).is_some_and(|hp| hp > 0) && inside(px, py, x, y, radius) {
                w.circle_kill(entity, radius);
            }
        }
    }

    /// The referees' ticks in the object pass; one may unfreeze the field.
    pub(super) fn referee_pass(w: &mut impl LadderWorld) {
        if w.ladder().touchdown.is_none() {
            return;
        }
        let width = w.arena_width();
        let t = touchdown_mut(w);
        let mut unfreeze = false;
        for referee in &mut t.referees {
            unfreeze |= referee.tick();
        }
        t.referees.retain(|referee| !referee.gone(width));
        // No queued-play purge: libg skips it in replays (0x10493d4); craft 20261203-040933's Cannon runs across it.
        if unfreeze {
            t.frozen = false;
        }
    }

    /// Touchdown's end: the target reached, a side ahead in overtime, or time up (libg 0xfff81c).
    pub(super) fn touchdown_decided(&self, t: &Touchdown) -> bool {
        let reached = t.touchdowns.iter().any(|&n| n >= t.target);
        let ahead = t.touchdowns[0] != t.touchdowns[1];
        self.end_timer_ms > 0 || reached || (self.timeline.overtime() && ahead) || self.timeline.time_up()
    }
}
