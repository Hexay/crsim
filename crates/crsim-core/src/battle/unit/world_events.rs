//! The world's side of the observer calls: each stamps the world's tick (the tick of the last
//! pre-pass) and is recorded while someone listens, args as the event log renders them.
//! Split into world_events/*.rs (`impl WorldEvents`); values.rs renders args.
//! Args: `tick` first, then the call's own in order. An entity, view, SpawnHost or ActionOwner is
//! its id (`Option<i32>` where the caller may pass none); entity lists
//! `&[i32]`; nullable strings `Option<&str>`; boxed Integer `Option<i32>`. DamageResult, Area and
//! BuffData render from their structs; Outcome and BuffInstance(s) arrive rendered
//! (`values::outcome/buff_instance/buff_instances(w, ..)`), as do the beans whose Rust type is not
//! settled: MovementState, Reflection, ChampionController, ChampionView lists, BattleAction,
//! Berserk.Event, GoblinHutLifeState.Event, TargetIndicatorAttack.Event, ShapeSelector.Step,
//! AreaEffectEntity.Pull lists and Choice. A value derived before the observer hears it
//! (a name, a side, a current target) is the caller's to pass; the fn's doc says which.
//! afterPrePass/afterPostHooks record nothing: the event log drops them.

mod abilities;
mod action_runs;
mod arena;
mod arena_deaths;
mod arena_kills;
mod arena_late;
mod buffs;
mod champions;
mod lift_runs;
mod owner_runs;
mod projectile_runs;
mod summon_runs;
pub mod trace;
pub mod trace_window;
mod units;
pub mod values;

use super::world_observer::{EventValue, WorldEvent};

#[derive(Clone, Debug, Default)]
pub struct WorldEvents {
    listening: bool,
    log: Vec<WorldEvent>,
    shown_gains: [i32; 2],
    tracing: bool,
    traced: Vec<trace::TraceCall>,
}

impl WorldEvents {
    /// `add(observer)`: from now on every call is recorded.
    pub fn listen(&mut self) {
        self.listening = true;
    }

    pub fn listening(&self) -> bool {
        self.listening
    }

    /// The calls since the last drain.
    pub fn drain(&mut self) -> Vec<WorldEvent> {
        std::mem::take(&mut self.log)
    }

    /// The elixir gains the game shows both players, in elixir scale.
    pub fn take_shown_gain(&mut self, side: i32) -> i32 {
        std::mem::take(&mut self.shown_gains[side as usize])
    }

    pub fn clear_shown_gains(&mut self) {
        self.shown_gains = [0; 2];
    }

    fn record(&mut self, name: &'static str, tick: i32, mut args: Vec<EventValue>) {
        if self.listening {
            args.insert(0, EventValue::int(tick));
            self.log.push(WorldEvent { name, args });
        }
    }
}
