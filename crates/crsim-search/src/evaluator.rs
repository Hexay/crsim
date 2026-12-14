//! The batched prior/value callback. A Python binding implements `Evaluator` by handing the batch's
//! buffers to the net (one forward per call) and copying its outputs back.

use crate::actions::{ENV_ACTIONS, JOINT, OBS_INTS};

/// One evaluation batch: `len` states, contiguous, row after row.
#[derive(Default)]
pub struct Batch {
    pub obs: Vec<i32>,
    pub masks: Vec<u8>,
    pub len: usize,
}

impl Batch {
    pub fn clear(&mut self) {
        self.obs.clear();
        self.masks.clear();
        self.len = 0;
    }

    pub fn push(&mut self, obs: &[i32], mask: &[u8]) -> usize {
        assert_eq!((obs.len(), mask.len()), (OBS_INTS, ENV_ACTIONS));
        self.obs.extend_from_slice(obs);
        self.masks.extend_from_slice(mask);
        self.len += 1;
        self.len - 1
    }
}

/// What the evaluator writes: `JOINT` logits per state (illegal entries are ignored) and a value in [-1, 1]
/// from the observed seat's view.
#[derive(Default)]
pub struct Output {
    pub logits: Vec<f32>,
    pub values: Vec<f32>,
}

impl Output {
    pub fn resize(&mut self, len: usize) {
        self.logits.clear();
        self.logits.resize(len * JOINT, 0.0);
        self.values.clear();
        self.values.resize(len, 0.0);
    }

    pub fn logits_of(&self, i: usize) -> &[f32] {
        &self.logits[i * JOINT..(i + 1) * JOINT]
    }
}

pub trait Evaluator {
    /// Fills `out` (already sized to `batch.len`) for every state of the batch.
    fn evaluate(&mut self, batch: &Batch, out: &mut Output);

    /// Whether `evaluate`'s values are worth using at the leaves; when false the search asks the env's
    /// `fallback_value` (a hand evaluation) instead and calls `evaluate` only for root priors.
    fn has_value(&self) -> bool;
}

/// No net: uniform logits and no value, so leaves fall back to the hand evaluation. The search's
/// `heuristic_boost` then tilts the prior toward the scripted policy's action.
pub struct NoNet;

impl Evaluator for NoNet {
    fn evaluate(&mut self, _batch: &Batch, out: &mut Output) {
        out.logits.fill(0.0);
        out.values.fill(0.0);
    }

    fn has_value(&self) -> bool {
        false
    }
}
