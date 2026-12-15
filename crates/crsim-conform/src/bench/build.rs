//! Construction cost, what an RL reset pays: building a case's battle (tables already loaded), and a
//! re-deal of side 0's unchanged deck (`replace_unplayed_cards` with no index). Bytes and calls count
//! only under the `Counting` allocator.

use std::sync::Arc;
use std::time::Instant;

use crsim_tables::battle::data::game_tables::GameTables;

use crsim_tables::alloc_count::{Usage, measuring};
use super::{Case, battle};

#[derive(Default)]
pub struct Cost {
    pub micros: f64,
    pub bytes: u64,
    pub allocs: u64,
}

/// Mean build and re-deal cost over `cases`, each timed `reps` times after one counted run.
pub fn measure(cases: &[Case], tables: &Arc<GameTables>, reps: u32) -> Result<(Cost, Cost), String> {
    let (mut build, mut redeal) = (Cost::default(), Cost::default());
    for case in cases {
        let (built, usage) = measuring(|| battle(case, tables));
        let mut built = built?;
        add(&mut build, &usage);
        let (_, usage) = measuring(|| built.replace_unplayed_cards(0, &[], &[]));
        add(&mut redeal, &usage);
        let start = Instant::now();
        for _ in 0..reps {
            std::hint::black_box(battle(case, tables)?);
        }
        build.micros += start.elapsed().as_secs_f64() * 1e6 / f64::from(reps.max(1));
        let start = Instant::now();
        for _ in 0..reps {
            built.replace_unplayed_cards(0, &[], &[]);
        }
        redeal.micros += start.elapsed().as_secs_f64() * 1e6 / f64::from(reps.max(1));
    }
    let n = cases.len().max(1) as u64;
    for cost in [&mut build, &mut redeal] {
        cost.micros /= n as f64;
        cost.bytes /= n;
        cost.allocs /= n;
    }
    Ok((build, redeal))
}

fn add(cost: &mut Cost, usage: &Usage) {
    cost.bytes += usage.bytes;
    cost.allocs += usage.calls;
}
