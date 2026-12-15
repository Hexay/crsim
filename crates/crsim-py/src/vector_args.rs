//! The flat argument and row shapes of `_crsim.VectorEnv`'s calls, and numpy views of its buffers.

use numpy::ndarray::ArrayView1;
use numpy::{Element, PyArray1};
use pyo3::prelude::*;

use crsim_env::config::SideSetup;

use crate::value_error;
use crate::vector::VectorEnv;

/// A battle's side setup `(towers, king_level, tower_level, card_levels)`, None for the defaults.
pub(crate) type PySetup = Option<(String, i32, i32, Vec<i32>)>;

/// `(card id, radius, damage, tower_damage, hits_air, hits_ground, roll, max_targets)`.
pub(crate) type SpellRow = (i32, i64, i64, i64, bool, bool, i64, i64);

/// `(card id, unit id, range, buildings_only, building, hitpoints)`.
pub(crate) type UnitRow = (i32, i32, i32, bool, bool, i32);

pub(crate) fn setups(rows: Option<Vec<PySetup>>) -> Option<Vec<Option<SideSetup>>> {
    rows.map(|r| {
        r.into_iter()
            .map(|s| s.map(|(towers, king_level, tower_level, card_levels)| SideSetup { towers, king_level, tower_level, card_levels }))
            .collect()
    })
}

/// A numpy view of one of the vector's buffers, which never move after construction.
pub(crate) fn view<'py, T: Element>(owner: &Bound<'py, VectorEnv>, data: &[T]) -> Bound<'py, PyArray1<T>> {
    // SAFETY: the buffer lives as long as `owner`, which the array holds, and is never reallocated.
    unsafe {
        let v = ArrayView1::from_shape_ptr(data.len(), data.as_ptr());
        PyArray1::borrow_from_array(&v, owner.clone().into_any())
    }
}

pub(crate) fn usizes(v: &[i32]) -> PyResult<Vec<usize>> {
    v.iter().map(|&i| usize::try_from(i).map_err(|_| value_error(format!("a negative index {i}")))).collect()
}
