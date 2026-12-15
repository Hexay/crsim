//! Decoded records by row name: a row is not decoded on every call; a
//! decode reads only the tables, so its answer (a refusal too) is kept and handed out again.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use rustc_hash::FxBuildHasher;

use crate::battle::data::failure::Built;

/// Looked up by name only, never iterated, so a fast hasher is safe.
pub struct RecordCache<T>(Mutex<HashMap<String, Built<Arc<T>>, FxBuildHasher>>);

impl<T> Default for RecordCache<T> {
    fn default() -> Self {
        RecordCache(Mutex::new(HashMap::default()))
    }
}

impl<T> RecordCache<T> {
    /// Gotcha: the lock is not held across `decode`, which may ask the facade for other records.
    pub fn get_or_decode(&self, name: &str, decode: impl FnOnce() -> Built<T>) -> Built<Arc<T>> {
        if let Some(known) = self.0.lock().expect("record cache poisoned").get(name) {
            return known.clone();
        }
        let decoded = decode().map(Arc::new);
        self.0
            .lock()
            .expect("record cache poisoned")
            .insert(name.to_owned(), decoded.clone());
        decoded
    }
}
