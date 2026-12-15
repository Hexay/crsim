//! `_crsim.VectorEnv`: crsim-env's VecEnv with flat arguments (`crsim.VectorBattle` shapes them).
//! Steps, resets, forks and starts release the GIL.

use std::collections::BTreeMap;

use numpy::PyArray1;
use pyo3::prelude::*;

use crsim_env::config::EnvConfig;
use crsim_env::ladder::Shared;
use crsim_env::vector::{ForkDeal, VecEnv};

use crate::vector_args::{PySetup, SpellRow, UnitRow, setups, usizes, view};
use crate::{tables, value_error};

#[pyclass(module = "crsim._crsim")]
pub struct VectorEnv {
    inner: VecEnv,
}

#[pymethods]
impl VectorEnv {
    #[new]
    #[pyo3(signature = (tables_folder, count, threads, decision_ticks=None, level=None, tower_level=None,
        max_ticks=None, mask_version=None, arena=None))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        tables_folder: &str,
        count: usize,
        threads: usize,
        decision_ticks: Option<i32>,
        level: Option<i32>,
        tower_level: Option<i32>,
        max_ticks: Option<i32>,
        mask_version: Option<i32>,
        arena: Option<String>,
    ) -> PyResult<Self> {
        let base = EnvConfig::default();
        let config = EnvConfig {
            decision_ticks: decision_ticks.unwrap_or(base.decision_ticks),
            level: level.unwrap_or(base.level),
            tower_level: tower_level.unwrap_or(base.tower_level),
            max_ticks: max_ticks.unwrap_or(base.max_ticks),
            fault_bundles: None,
            mask_version: mask_version.unwrap_or(base.mask_version),
            arena,
        }
        .checked()
        .map_err(value_error)?;
        let shared = Shared::new(tables(tables_folder)?, config).map_err(value_error)?;
        let inner = VecEnv::new(shared, count, threads).map_err(value_error)?;
        Ok(VectorEnv { inner })
    }

    fn threads(&self) -> usize {
        self.inner.threads()
    }

    fn metadata_json(&self) -> String {
        self.inner.metadata_json()
    }

    fn observations<'py>(slf: &Bound<'py, Self>) -> Bound<'py, PyArray1<i32>> {
        view(slf, &slf.borrow().inner.obs)
    }

    fn masks<'py>(slf: &Bound<'py, Self>) -> Bound<'py, PyArray1<u8>> {
        view(slf, &slf.borrow().inner.masks)
    }

    fn actions<'py>(slf: &Bound<'py, Self>) -> Bound<'py, PyArray1<i32>> {
        view(slf, &slf.borrow().inner.actions)
    }

    fn rewards<'py>(slf: &Bound<'py, Self>) -> Bound<'py, PyArray1<f32>> {
        view(slf, &slf.borrow().inner.rewards)
    }

    fn dones<'py>(slf: &Bound<'py, Self>) -> Bound<'py, PyArray1<u8>> {
        view(slf, &slf.borrow().inner.dones)
    }

    fn infos<'py>(slf: &Bound<'py, Self>) -> Bound<'py, PyArray1<i32>> {
        view(slf, &slf.borrow().inner.infos)
    }

    #[pyo3(signature = (seeds, deck0, deck1, slots0=None, slots1=None, setups0=None, setups1=None))]
    #[allow(clippy::too_many_arguments)]
    fn reset(
        &mut self,
        py: Python<'_>,
        seeds: Vec<i32>,
        deck0: Vec<String>,
        deck1: Vec<String>,
        slots0: Option<Vec<i32>>,
        slots1: Option<Vec<i32>>,
        setups0: Option<Vec<PySetup>>,
        setups1: Option<Vec<PySetup>>,
    ) -> PyResult<()> {
        let (s0, s1) = (setups(setups0), setups(setups1));
        let count = self.inner.count();
        let args = VecEnv::args_of(count, &deck0, &deck1, slots0.as_deref(), slots1.as_deref(), [s0.as_deref(), s1.as_deref()])
            .map_err(value_error)?;
        self.detached(py, |inner| inner.reset(&seeds, args))
    }

    fn reset_env(&mut self, py: Python<'_>, index: usize, seed: i32) -> PyResult<()> {
        self.detached(py, |inner| inner.reset_env(index, seed))
    }

    fn set_autoreset(&mut self, autoreset: bool) {
        self.inner.set_autoreset(autoreset);
    }

    fn set_autoreset_seeds(&mut self, low: i32, high: i32) -> PyResult<()> {
        self.inner.set_autoreset_seeds(low, high).map_err(value_error)
    }

    fn autoreset_seeds(&self) -> (i32, i32) {
        self.inner.autoreset_seeds()
    }

    fn episode_seed(&self, index: usize) -> i32 {
        self.inner.episode_seed(index)
    }

    fn step(&mut self, py: Python<'_>) -> PyResult<()> {
        self.detached(py, VecEnv::step)
    }

    #[pyo3(signature = (seed=None))]
    fn set_lookahead_reseed(&mut self, seed: Option<i64>) {
        self.inner.set_lookahead_reseed(seed);
    }

    /// `source` None (or this vector) forks from this vector's own battle.
    #[pyo3(signature = (source, index, seat, targets, shuffles=None, seeds=None, cards=None, card_slots=None))]
    #[allow(clippy::too_many_arguments)]
    fn fork_from(
        slf: &Bound<'_, Self>,
        source: Option<&Bound<'_, VectorEnv>>,
        index: usize,
        seat: i32,
        targets: Vec<i32>,
        shuffles: Option<Vec<i64>>,
        seeds: Option<Vec<i64>>,
        cards: Option<Vec<Vec<String>>>,
        card_slots: Option<Vec<Vec<i32>>>,
    ) -> PyResult<()> {
        let targets = usizes(&targets)?;
        let deal = ForkDeal { shuffles, seeds, cards, card_slots };
        let other = source.filter(|s| !s.is(slf)).map(|s| s.borrow());
        let mut this = slf.borrow_mut();
        let source = other.as_ref().map(|o| &o.inner);
        this.detached(slf.py(), |inner| inner.fork_from(source, index, seat, &targets, &deal))
    }

    fn enemy_seen(&self, index: usize, seat: i32) -> PyResult<Vec<String>> {
        self.checked(index, seat)?;
        Ok(self.inner.env(index).enemy_seen(seat).to_vec())
    }

    fn enemy_unseen_slots(&self, index: usize, seat: i32) -> PyResult<Vec<i32>> {
        self.checked(index, seat)?;
        Ok(self.inner.env(index).enemy_unseen_slots(seat))
    }

    fn enemy_dealt(&self, index: usize, seat: i32) -> PyResult<Vec<String>> {
        self.checked(index, seat)?;
        Ok(self.inner.env(index).enemy_dealt(seat))
    }

    /// Flat `(n, seat_ints + info_ints)` rows.
    fn lookahead<'py>(
        &mut self,
        py: Python<'py>,
        indices: Vec<i32>,
        seats: Vec<i32>,
        actions: Vec<i32>,
        horizon_ticks: i32,
    ) -> PyResult<Bound<'py, PyArray1<i32>>> {
        let indices = usizes(&indices)?;
        let inner = &mut self.inner;
        let rows = py.detach(|| inner.lookahead(&indices, &seats, &actions, horizon_ticks)).map_err(value_error)?;
        Ok(PyArray1::from_vec(py, rows))
    }

    /// `(kind, error_class, message, signature, tick)` of the fault that ended a battle's episode.
    fn fault(&self, index: usize) -> Option<(String, String, String, String, i32)> {
        self.inner.fault(index).map(|f| {
            (f.kind.name().to_lowercase(), f.error_class.clone(), f.message.clone(), f.signature.clone(), f.tick)
        })
    }

    fn fault_counts(&self) -> BTreeMap<String, i32> {
        self.inner.fault_counts().clone()
    }

    fn start_from_replays(&mut self, py: Python<'_>, indices: Vec<i32>, replays: Vec<String>, ticks: Vec<i32>) -> PyResult<()> {
        let indices = usizes(&indices)?;
        let texts: Vec<&str> = replays.iter().map(String::as_str).collect();
        self.detached(py, |inner| inner.start_from_replays(&indices, &texts, &ticks).map_err(|e| e.message().to_owned()))
    }

    fn replay_json(&self, index: usize) -> PyResult<String> {
        self.inner.replay_json(index).map_err(value_error)
    }

    /// Refuses an exported vocabulary (JSON text) that numbers names differently from these tables.
    fn check_vocabulary(&self, exported: &str) -> PyResult<()> {
        let exported: serde_json::Value = serde_json::from_str(exported).map_err(value_error)?;
        self.inner.shared().vocabulary.check_same(&exported).map_err(value_error)
    }

    fn is_deck_card(&self, name: &str) -> bool {
        self.inner.shared().vocabulary.is_deck_card(name)
    }

    fn spell_facts(&self, level: i32) -> PyResult<Vec<SpellRow>> {
        let facts = crsim_env::facts::spell_facts(self.inner.shared(), level).map_err(value_error)?;
        Ok(facts
            .into_iter()
            .map(|(c, f)| (c, f.radius, f.damage, f.tower_damage, f.hits_air, f.hits_ground, f.roll, f.max_targets))
            .collect())
    }

    fn unit_facts(&self, level: i32) -> PyResult<Vec<UnitRow>> {
        let facts = crsim_env::facts::unit_facts(self.inner.shared(), level).map_err(value_error)?;
        Ok(facts.into_iter().map(|(c, f)| (c, f.unit, f.range, f.buildings_only, f.building, f.hitpoints)).collect())
    }
}

impl VectorEnv {
    pub(crate) fn vec_env(&self) -> &VecEnv {
        &self.inner
    }

    /// Runs a call on the vector without the GIL.
    fn detached<E: ToString + Send>(&mut self, py: Python<'_>, call: impl FnOnce(&mut VecEnv) -> Result<(), E> + Send) -> PyResult<()> {
        let inner = &mut self.inner;
        py.detach(|| call(inner)).map_err(|e| value_error(e.to_string()))
    }

    fn checked(&self, index: usize, seat: i32) -> PyResult<()> {
        if index >= self.inner.count() {
            return Err(value_error(format!("no environment {index} in {}", self.inner.count())));
        }
        if !(0..2).contains(&seat) {
            return Err(value_error(format!("a seat is 0 or 1, got {seat}")));
        }
        Ok(())
    }
}
