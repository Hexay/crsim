//! Battles started mid-replay (each slot takes an env driven to its replay's start tick), and
//! an episode written back as a replay.

use std::collections::HashSet;

use crsim_core::battle::replay::scenario_writer::ScenarioWriter;
use serde_json::Value;

use crate::ladder::ResetArgs;
use crate::replay_run::{self, StartError};

use super::VecEnv;

impl VecEnv {
    /// `startFromReplays(indices, replays, ticks)`: `Err` names the environment, an unsupported
    /// replay as `StartError::Unsupported`.
    pub fn start_from_replays(&mut self, indices: &[usize], replays: &[&str], ticks: &[i32]) -> Result<(), StartError> {
        let n = indices.len();
        if replays.len() != n || ticks.len() != n {
            return Err(StartError::Argument(format!("a replay and a start tick for each of the {n} environments")));
        }
        let mut seen = HashSet::new();
        for &index in indices {
            if index >= self.count() {
                return Err(StartError::Argument(format!("no environment {index} in {}", self.count())));
            }
            if !seen.insert(index) {
                return Err(StartError::Argument(format!("environment {index} is given twice")));
            }
        }
        let shared = self.shared().clone();
        let starts = self.map(n, |r| {
            let replay: Value = serde_json::from_str(replays[r])
                .map_err(|e| StartError::Argument(format!("an unreadable replay: {e}")))?;
            let run = replay_run::start(&shared, &replay, ticks[r])?;
            let env = &run.env;
            let sides = env.setups_of(&run.plan).map_err(StartError::Argument)?;
            for side in 0..2 {
                env.check_deck(&run.plan.decks[side], &run.plan.slot_flags[side]).map_err(StartError::Argument)?;
                env.check_setup(&run.plan.decks[side], Some(&sides[side])).map_err(StartError::Argument)?;
            }
            Ok((run, sides))
        });
        let mut runs = Vec::with_capacity(n);
        for (r, start) in starts.into_iter().enumerate() {
            match start {
                Ok(run) => runs.push(run),
                Err(StartError::Unsupported(m)) => {
                    return Err(StartError::Unsupported(format!("environment {}: {m}", indices[r])));
                }
                Err(StartError::Argument(m)) => return Err(StartError::Argument(format!("environment {}: {m}", indices[r]))),
            }
        }
        for (&index, (run, sides)) in indices.iter().zip(runs) {
            self.copy_buffers_into(index, &run.buffers);
            let plan = &run.plan;
            let slot = &mut self.slots[index];
            slot.fault = None;
            slot.uncounted = false;
            slot.episode_seed = plan.seed;
            slot.args = ResetArgs {
                seed: plan.seed,
                decks: [plan.decks[0].clone(), plan.decks[1].clone()],
                slots: [plan.slot_flags[0].clone(), plan.slot_flags[1].clone()],
                setups: [Some(sides[0].clone()), Some(sides[1].clone())],
            };
            slot.env = run.env;
            self.dones[index] = 0;
        }
        self.started = true;
        Ok(())
    }

    /// `replayJson(index)`: the episode so far as a replay document of the tables' data version.
    pub fn replay_json(&self, index: usize) -> Result<String, String> {
        let env = self.running(index)?;
        if !env.started() {
            return Err(format!("environment {index} plays no Ladder battle"));
        }
        let writer = ScenarioWriter::new(&self.shared().tables);
        let battle = env.battle();
        let plan = writer.plan_with_levels(battle, &env.deck_levels(), &env.arenas()?).map_err(|f| f.message().to_owned())?;
        let doc = writer.write_until(&plan, battle.battle.tick()).map_err(|f| f.message().to_owned())?;
        Ok(doc.to_string())
    }
}
