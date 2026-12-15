//! Memory per step: allocation calls and bytes per step over a case's run, the run's live-heap
//! peak, and the battle-state size at the end (the bytes one clone allocates).

use std::sync::Arc;

use crsim_tables::battle::data::game_tables::GameTables;

use crsim_tables::alloc_count::measuring;
use super::{Case, battle};

#[derive(Default)]
pub struct Memory {
    pub steps: u64,
    pub calls: u64,
    pub bytes: u64,
    /// The largest run peak and end state over the cases.
    pub peak: u64,
    pub state: u64,
}

pub fn measure(cases: &[Case], tables: &Arc<GameTables>) -> Result<Vec<(String, Memory)>, String> {
    let mut groups: Vec<(String, Memory)> = Vec::new();
    for case in cases {
        let mut battle = battle(case, tables)?;
        let (steps, run) = measuring(|| {
            let mut steps = 0;
            while steps < case.ticks as u64 && !battle.is_over() {
                battle.step();
                steps += 1;
            }
            steps
        });
        let (copy, state) = measuring(|| battle.clone());
        drop(copy);
        let at = match groups.iter().position(|(g, _)| *g == case.group) {
            Some(at) => at,
            None => {
                groups.push((case.group.clone(), Memory::default()));
                groups.len() - 1
            }
        };
        let m = &mut groups[at].1;
        m.steps += steps;
        m.calls += run.calls;
        m.bytes += run.bytes;
        m.peak = m.peak.max(run.peak);
        m.state = m.state.max(state.bytes);
    }
    Ok(groups)
}
