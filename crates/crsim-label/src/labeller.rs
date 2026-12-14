//! `ReplayLabeller.label`: a replay's rows on crsim_env's replay run, each seat's first command of a decision
//! window its label.

use std::sync::Arc;

use serde_json::Value;

use crsim_core::battle::deploy::deploy_card::DeployCard;
use crsim_core::battle::replay::replay_scenario::ReplayScenario;
use crsim_core::battle::replay::scenario_plan::{Ability, Play, ScenarioPlan};
use crsim_core::battle::replay::scenario_shape::ScenarioShape;
use crsim_core::battle::replay::scenario_error::ScenarioError;
use crsim_env::fault::{self, CoreFailure};
use crsim_env::ladder::Shared;
use crsim_env::replay_run::{Command, Gave, Hooks, Run};
use crsim_env::schema::{self, ACTIONS, MASK_LANDING_TILES, SEAT_INTS, WAIT};
use crsim_tables::jnode::JNode;

use crate::labels::{
    COLLISION, Counts, GIVEN_AS_RECORDED, INEXPRESSIBLE, LABEL_MASKED, Labels, Layout, POINT_UNMATCHED, UNPROMISED,
};
use crate::outcome::{self, End};
use crate::scrub;
use crate::tile::{slot_at, tile};

/// A seat's label of the window under way, before its row is written.
#[derive(Clone, Copy, Default)]
struct Pending {
    action: i32,
    flags: i32,
    taken: bool,
    index: i32,
}

impl Pending {
    fn cleared() -> Self {
        Pending { action: WAIT, flags: 0, taken: false, index: -1 }
    }
}

/// The hooks' state: the row's observation and mask (both seats), the seats' pending labels, the counts.
struct Window {
    observation: Vec<i32>,
    mask: Vec<u8>,
    pending: [Pending; 2],
    first: bool,
    landing: bool,
    counts: Counts,
}

impl Window {
    /// The decision's observation and mask, copying only each seat's counted rows (`Layout::copy_seat`).
    fn take(&mut self, obs: &[i32], mask: &[u8]) {
        let layout = Layout::of(SEAT_INTS);
        for (dst, src) in self.observation.as_chunks_mut::<SEAT_INTS>().0.iter_mut().zip(obs.as_chunks::<SEAT_INTS>().0) {
            layout.copy_seat(dst, src);
        }
        self.mask.copy_from_slice(mask);
    }

    fn set_label(&mut self, side: i32, action: i32) {
        let label = &mut self.pending[side as usize];
        label.action = action;
        self.counts.add("labelled", 1);
        if self.mask[side as usize * ACTIONS as usize + action as usize] == 0 {
            self.counts.add("label_masked", 1);
            label.flags |= LABEL_MASKED;
        }
    }

    fn inexpressible(&mut self, side: i32, count: &str) {
        self.counts.add(count, 1);
        self.pending[side as usize].flags |= INEXPRESSIBLE;
    }
}

impl Hooks for Window {
    fn decision_begins(&mut self, _run: &Run) {
        self.pending = [Pending::cleared(); 2];
    }

    fn command(&mut self, _run: &Run, command: &Command) {
        let label = &mut self.pending[command.side() as usize];
        self.first = !label.taken;
        if self.first {
            label.taken = true;
            label.index = command.index();
        } else {
            self.counts.add("collisions", 1);
            label.flags |= COLLISION;
        }
    }

    fn play(&mut self, run: &mut Run, play: &Play, _deck_index: i32, option_known: bool, searched: Option<&DeployCard>) {
        if !self.first {
            return;
        }
        let card = run.env.vocabulary().id(&play.card);
        match slot_at(&self.observation, play.side, card) {
            None => self.inexpressible(play.side, "not_in_hand"),
            Some(_) if !option_known => self.inexpressible(play.side, "option_differs"),
            Some(slot) => {
                let t = tile(run.env.battle(), searched, play.side, play.x, play.y, self.landing);
                if !t.matched {
                    self.counts.add("point_unmatched", 1);
                    self.pending[play.side as usize].flags |= POINT_UNMATCHED;
                }
                self.set_label(play.side, schema::play(slot, t.col, t.row));
            }
        }
    }

    fn ability(&mut self, _run: &mut Run, ability: &Ability, slot: Option<i32>) {
        if self.first {
            match slot {
                None => self.inexpressible(ability.side, "ability_unit_unknown"),
                Some(slot) => self.set_label(ability.side, schema::ability(slot)),
            }
        }
    }

    fn gave(&mut self, _run: &Run, command: &Command, gave: Gave) {
        let count = match gave {
            Gave::Given => return,
            Gave::RefusedAtGiving => "refused_at_giving",
            Gave::PointMoved => "point_moved",
            Gave::NotModelled => "not_modelled_at_giving",
        };
        self.counts.add(count, 1);
        self.counts.add("given_as_recorded", 1);
        self.pending[command.side() as usize].flags |= GIVEN_AS_RECORDED;
    }
}

/// `ReplayLabeller.label(replay)`, of replays the game client records.
pub fn label(shared: &Arc<Shared>, replay: &Value) -> Labels {
    let mut labels = Labels::default();
    labelled(shared, replay, false, &mut labels);
    labels
}

/// `label` into `labels` (its buffers reused), and the run's end for crsim-outcome's line where the run tells
/// it (`outcome::past_end`).
pub fn label_and_end_into(shared: &Arc<Shared>, replay: &Value, labels: &mut Labels) -> Option<End> {
    labelled(shared, replay, true, labels)
}

fn labelled(shared: &Arc<Shared>, replay: &Value, past_end: bool, labels: &mut Labels) -> Option<End> {
    labels.reset(shared.config.decision_ticks, SEAT_INTS, ACTIONS as usize);
    if let Some((feature, input)) = scrub::refusal(replay) {
        labels.refusal = Some(format!("unsupported: {feature} ({input})"));
        return None;
    }
    let translated = fault::caught(|| ReplayScenario::new(&shared.tables, ScenarioShape::Replay).translate(JNode::new(replay)));
    labels.refusal = Some(match translated {
        Ok(Ok(plan)) => return labelled_run(shared, replay, plan, labels, past_end),
        Ok(Err(ScenarioError::Unsupported(u))) => format!("unsupported: {} ({})", u.feature, u.input),
        Ok(Err(ScenarioError::Failure(f))) => format!("unreadable: {}", f.message()),
        Err(payload) => format!("unreadable: {}", fault::panic_message(&*payload)),
    });
    None
}

fn labelled_run(shared: &Arc<Shared>, replay: &Value, plan: ScenarioPlan, labels: &mut Labels, past_end: bool) -> Option<End> {
    let config = &shared.config;
    let end_tick = replay.get("endTick").and_then(Value::as_i64).map_or(-1, |t| t as i32);
    labels.reserve_to(end_tick);
    let (plays, abilities) = (plan.plays.len() as i32, plan.abilities.len() as i32);
    let mut run = Run::new(shared.clone(), plan, end_tick);
    let mut window = Window {
        observation: vec![0; 2 * SEAT_INTS],
        mask: vec![0; 2 * ACTIONS as usize],
        pending: [Pending::cleared(); 2],
        first: false,
        landing: config.mask_version == MASK_LANDING_TILES,
        counts: Counts::default(),
    };
    let outcome = fault::caught(|| drive(&mut run, &mut window, labels));
    let tick_now = |run: &Run| fault::caught(|| run.tick()).unwrap_or(0);
    labels.refusal = match outcome {
        Ok(Ok(())) => None,
        Ok(Err(e)) => Some(e),
        Err(payload) => Some(match payload.downcast::<CoreFailure>() {
            Ok(core) => format!("the battle core failed at tick {}: {}", tick_now(&run), thrown(&core)),
            Err(other) => format!("failed at tick {}: IllegalState: {}", tick_now(&run),
                                  fault::panic_message(&*other)),
        }),
    };
    labels.stop_tick = tick_now(&run);
    labels.mirror_fs = run.env.commands().mirror_fs_moved;
    let mut counts = window.counts;
    counts.add("decisions", run.decisions);
    counts.add("rows", labels.rows() as i32);
    counts.add("commands", run.command_count as i32);
    counts.add("plays", plays);
    counts.add("abilities", abilities);
    let inexpressible = counts.get("not_in_hand") + counts.get("ability_unit_unknown") + counts.get("option_differs");
    counts.add("inexpressible", inexpressible);
    counts.add("after_end", run.commands_from(labels.stop_tick) as i32);
    labels.counts = counts;
    if past_end && labels.refusal.is_none() { outcome::past_end(&mut run) } else { None }
}

/// The decisions to the end: each row written from the observation and mask before its window's commands.
fn drive(run: &mut Run, window: &mut Window, labels: &mut Labels) -> Result<(), String> {
    run.reset();
    while !run.env.done() && !run.at_end() {
        let decision_tick = run.tick();
        window.take(&run.buffers.obs, &run.buffers.masks);
        run.drive_decision(window).map_err(|e| match e {
            ScenarioError::Unsupported(u) => format!("unsupported at tick {}: {} ({})", run.tick(), u.feature, u.input),
            ScenarioError::Failure(f) => format!("failed at tick {}: {}", run.tick(), f.message()),
        })?;
        let [p0, p1] = window.pending;
        if p0.index >= 0 && p1.index >= 0 {
            let replay_first = if p0.index < p1.index { 0 } else { 1 };
            if replay_first != run.decisions % 2 {
                window.counts.add("order_differs", 1);
            }
        }
        for seat in 0..2 {
            if run.unpromised(seat, decision_tick) {
                window.pending[seat as usize].flags |= UNPROMISED;
                window.counts.add("rows_unpromised", 1);
            }
            let p = window.pending[seat as usize];
            labels.add(&window.observation, &window.mask, seat, p.action, decision_tick, p.flags);
        }
        run.decisions += 1;
    }
    Ok(())
}

/// The core's failure in the pinned refusal format: its kind, then its message.
fn thrown(core: &CoreFailure) -> String {
    format!("{}: {}", core.error_class, core.message)
}
