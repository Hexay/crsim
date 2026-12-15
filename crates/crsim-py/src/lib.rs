//! `_crsim`: crsim-env's VecEnv, crsim-search's root search and crsim-bot's bots for Python. The `crsim`
//! package wraps it (`crsim.VectorBattle`); arrays are numpy views of the vector's own buffers.

mod bot;
mod search;
mod vector;
mod vector_args;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crsim_env::schema as s;
use crsim_tables::battle::data::game_tables::GameTables;

pub(crate) fn value_error(e: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(e.to_string())
}

/// Each tables folder loaded once per process.
pub(crate) fn tables(folder: &str) -> PyResult<Arc<GameTables>> {
    static LOADED: OnceLock<Mutex<HashMap<PathBuf, Arc<GameTables>>>> = OnceLock::new();
    let folder = std::fs::canonicalize(folder).map_err(|e| value_error(format!("no game tables folder at {folder}: {e}")))?;
    let mut loaded = LOADED.get_or_init(Default::default).lock().expect("the tables cache");
    if let Some(t) = loaded.get(&folder) {
        return Ok(t.clone());
    }
    let t = Arc::new(GameTables::load(&folder).map_err(|e| value_error(format!("tables: {e:?}")))?);
    loaded.insert(folder, t.clone());
    Ok(t)
}

/// The schema codes the metadata does not list (results, entity kinds, sizes, sentinels).
#[pyfunction]
fn codes(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    let d = PyDict::new(py);
    let results = PyDict::new(py);
    for (k, v) in [("running", s::RUNNING), ("won", s::WON), ("lost", s::LOST), ("draw", s::DRAW)] {
        results.set_item(k, v)?;
    }
    let kinds = PyDict::new(py);
    for (k, v) in [
        ("character", s::KIND_CHARACTER),
        ("tower", s::KIND_TOWER),
        ("projectile", s::KIND_PROJECTILE),
        ("area", s::KIND_AREA),
    ] {
        kinds.set_item(k, v)?;
    }
    d.set_item("results", results)?;
    d.set_item("kinds", kinds)?;
    for (k, v) in [
        ("winner_none", s::WINNER_NONE),
        ("winner_draw", s::WINNER_DRAW),
        ("deck_size", s::DECK_SIZE),
        ("width_units", s::WIDTH_UNITS),
        ("height_units", s::HEIGHT_UNITS),
        ("wait", s::WAIT),
        ("slot_evolution", s::SLOT_EVOLUTION),
        ("slot_hero", s::SLOT_HERO),
        ("form_evolved", s::FORM_EVOLVED),
        ("form_hero", s::FORM_HERO),
        ("no_state", s::NO_STATE),
        ("no_target", s::NO_TARGET),
        ("unknown", s::UNKNOWN),
    ] {
        d.set_item(k, v)?;
    }
    Ok(d)
}

/// The row names of one table of a tables folder, in the table's order.
#[pyfunction]
fn table_rows(folder: &str, table: &str) -> PyResult<Vec<String>> {
    let t = tables(folder)?;
    let table = t.table(table).map_err(|e| value_error(format!("{e:?}")))?;
    Ok(table.rows().map(|r| r.name().to_owned()).collect())
}

#[pymodule]
fn _crsim(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("SCHEMA_VERSION", s::VERSION)?;
    m.add_function(wrap_pyfunction!(codes, m)?)?;
    m.add_function(wrap_pyfunction!(table_rows, m)?)?;
    m.add_class::<vector::VectorEnv>()?;
    m.add_function(wrap_pyfunction!(search::gumbel_search, m)?)?;
    m.add_class::<bot::Bots>()?;
    Ok(())
}
