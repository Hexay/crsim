//! `_crsim.gumbel_search`: crsim-search's batched Gumbel root search over a vector's battles. The search
//! runs without the GIL; a Python `evaluate(obs, masks) -> (logits, values)` is called with it, once per phase.

use std::sync::Arc;

use numpy::{PyArray1, PyArrayMethods, PyReadonlyArray1, PyReadonlyArray2};
use pyo3::prelude::*;

use crsim_env::schema::SEAT_INTS;
use crsim_search::actions::{ENV_ACTIONS, JOINT, OBS_INTS};
use crsim_search::gumbel::Sigma;
use crsim_search::{Batch, EnvSearch, Evaluator, NoNet, Output, Rollout, SearchConfig, search};

use crate::value_error;
use crate::vector::VectorEnv;

const _: () = assert!(OBS_INTS == SEAT_INTS);

struct PyEvaluator {
    evaluate: Py<PyAny>,
    error: Option<PyErr>,
}

impl PyEvaluator {
    fn call(&self, py: Python<'_>, batch: &Batch, out: &mut Output) -> PyResult<()> {
        let obs = PyArray1::from_slice(py, &batch.obs).reshape([batch.len, OBS_INTS])?;
        let masks = PyArray1::from_slice(py, &batch.masks).reshape([batch.len, ENV_ACTIONS])?;
        let result = self.evaluate.bind(py).call1((obs, masks))?;
        let (logits, values): (PyReadonlyArray2<'_, f32>, PyReadonlyArray1<'_, f32>) = result.extract()?;
        let (logits, values) = (logits.as_array(), values.as_array());
        if logits.shape() != [batch.len, JOINT] || values.shape() != [batch.len] {
            return Err(value_error(format!(
                "evaluate gave logits {:?} and values {:?} for {} states (want [n, {JOINT}] and [n])",
                logits.shape(),
                values.shape(),
                batch.len
            )));
        }
        for (o, &l) in out.logits.iter_mut().zip(logits.iter()) {
            *o = l;
        }
        for (o, &v) in out.values.iter_mut().zip(values.iter()) {
            *o = v;
        }
        Ok(())
    }
}

impl Evaluator for PyEvaluator {
    fn evaluate(&mut self, batch: &Batch, out: &mut Output) {
        if self.error.is_some() {
            return;
        }
        if let Err(e) = Python::attach(|py| self.call(py, batch, out)) {
            self.error = Some(e);
        }
    }

    fn has_value(&self) -> bool {
        true
    }
}

fn rollout_of(name: &str) -> PyResult<Rollout> {
    match name {
        "wait" => Ok(Rollout::Wait),
        "scripted" => Ok(Rollout::Scripted),
        other => Err(value_error(format!("rollout is wait or scripted in crsim-search, not {other}"))),
    }
}

type Searched<'py> = (Bound<'py, PyArray1<i32>>, Bound<'py, PyArray1<f32>>, Bound<'py, PyArray1<f32>>);

/// `(joints [R], policies [R, JOINT] flat, root values [R])` for battles `envs` searched as `seats`.
/// `pool` holds the cards determinization deals the enemy's unseen places from.
#[pyfunction]
#[pyo3(signature = (vector, envs, seats, evaluate, pool, sampled, simulations, horizon, seed, c_visit=50.0,
    c_scale=1.0, rollout="wait", threads=None))]
#[allow(clippy::too_many_arguments)]
pub fn gumbel_search<'py>(
    py: Python<'py>,
    vector: &Bound<'py, VectorEnv>,
    envs: Vec<usize>,
    seats: Vec<i32>,
    evaluate: Option<Py<PyAny>>,
    pool: Vec<String>,
    sampled: usize,
    simulations: usize,
    horizon: i32,
    seed: u64,
    c_visit: f64,
    c_scale: f64,
    rollout: &str,
    threads: Option<usize>,
) -> PyResult<Searched<'py>> {
    if envs.len() != seats.len() {
        return Err(value_error(format!("{} envs and {} seats", envs.len(), seats.len())));
    }
    let this = vector.borrow();
    let vec = this.vec_env();
    let pool = Arc::new(pool);
    let mut roots = Vec::with_capacity(envs.len());
    for (&i, &seat) in envs.iter().zip(&seats) {
        if i >= vec.count() || !(0..2).contains(&seat) {
            return Err(value_error(format!("no battle {i} seat {seat} in {}", vec.count())));
        }
        if vec.env(i).done() || !vec.env(i).started() {
            return Err(value_error(format!("battle {i} is not running")));
        }
        roots.push(EnvSearch::new(vec.env_of(i).map_err(value_error)?, pool.clone()));
    }
    let cfg = SearchConfig {
        sampled,
        simulations,
        horizon,
        threads: threads.unwrap_or_else(|| vec.threads()),
        seed,
        sigma: Sigma { c_visit, c_scale },
        rollout: rollout_of(rollout)?,
        ..Default::default()
    };
    drop(this);
    let mut net = evaluate.map(|evaluate| PyEvaluator { evaluate, error: None });
    let results = py.detach(|| match net.as_mut() {
        Some(ev) => search(&roots, &seats, ev, &cfg),
        None => search(&roots, &seats, &mut NoNet, &cfg),
    });
    if let Some(e) = net.and_then(|n| n.error) {
        return Err(e);
    }
    let joints: Vec<i32> = results.iter().map(|r| r.joint as i32).collect();
    let policies: Vec<f32> = results.iter().flat_map(|r| r.policy.iter().copied()).collect();
    let values: Vec<f32> = results.iter().map(|r| r.root_value).collect();
    Ok((PyArray1::from_vec(py, joints), PyArray1::from_vec(py, policies), PyArray1::from_vec(py, values)))
}
