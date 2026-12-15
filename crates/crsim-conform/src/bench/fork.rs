//! Fork cost: `Standard1v1Battle::clone()` at given ticks, the op behind LadderEnv's fork. Bytes and calls count only under the `Counting` allocator. The split clones only
//! the holder's live slots, then only the rest (removed entities, kept readable), to bound what
//! sharing the dead ones would save.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

use crsim_core::battle::unit::battle_world::Slot;
use crsim_tables::battle::data::game_tables::GameTables;

use crsim_tables::alloc_count::measuring;
use super::{Case, battle};

pub struct Fork {
    pub id: String,
    pub tick: i32,
    pub slots: usize,
    pub micros: f64,
    pub bytes: u64,
    pub allocs: u64,
    pub live: usize,
    /// (µs, allocs) cloning the live slots alone, then the others alone.
    pub live_cost: (f64, u64),
    pub dead_cost: (f64, u64),
    /// µs to clone and step the copy once: what a search pays, copy-on-write copies included.
    pub clone_step: f64,
}

/// For each case, step to `tick` (skipped if the match ends first) and clone it `clones` times.
pub fn measure(cases: &[Case], tables: &Arc<GameTables>, tick: i32, clones: u32) -> Result<Vec<Fork>, String> {
    let mut out = Vec::new();
    for case in cases {
        let mut battle = battle(case, tables)?;
        let mut stepped = 0;
        while stepped < tick && !battle.is_over() {
            battle.step();
            stepped += 1;
        }
        if stepped < tick {
            continue;
        }
        let (copy, usage) = measuring(|| battle.clone());
        drop(copy);
        let (bytes, allocs) = (usage.bytes, usage.calls);
        let micros = timed(clones, || battle.clone());
        let live: BTreeSet<usize> = battle.world.holder.entities().iter().map(|e| e.index()).collect();
        let pick = |want_live: bool| -> Vec<&Slot> {
            let slots = battle.world.slots.iter().enumerate();
            slots.filter(|(i, _)| live.contains(i) == want_live).map(|(_, s)| s).collect()
        };
        let (live_slots, dead_slots) = (pick(true), pick(false));
        let split = |slots: &[&Slot]| {
            let copy = || slots.iter().map(|s| (*s).clone()).collect::<Vec<Slot>>();
            let (_, usage) = measuring(copy);
            (timed(clones, copy), usage.calls)
        };
        out.push(Fork {
            id: case.id.clone(),
            tick,
            slots: battle.world.slots.len(),
            micros,
            bytes,
            allocs,
            live: live_slots.len(),
            live_cost: split(&live_slots),
            dead_cost: split(&dead_slots),
            clone_step: timed(clones, || {
                let mut copy = battle.clone();
                copy.step();
                copy
            }),
        });
    }
    Ok(out)
}

fn timed<R>(times: u32, f: impl Fn() -> R) -> f64 {
    let start = Instant::now();
    for _ in 0..times {
        std::hint::black_box(f());
    }
    start.elapsed().as_secs_f64() * 1e6 / f64::from(times.max(1))
}
