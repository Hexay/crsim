//! The index's free result-list counter.
//! Gotcha: one counter per world, shared like the world's one index: `share` hands a visit the same
//! counter, while `clone` (a fork) copies its value into a counter of its own.

use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

#[derive(Debug)]
pub struct ResultListPool(Arc<AtomicI32>);

impl ResultListPool {
    pub fn new(free: i32) -> Self {
        ResultListPool(Arc::new(AtomicI32::new(free)))
    }

    pub fn share(&self) -> Self {
        ResultListPool(Arc::clone(&self.0))
    }

    pub fn get(&self) -> i32 {
        self.0.load(Ordering::Relaxed)
    }

    /// A load and a store, not an atomic add: a world steps on one thread at a time.
    pub fn add(&self, delta: i32) {
        self.0.store(self.get() + delta, Ordering::Relaxed);
    }
}

impl Clone for ResultListPool {
    fn clone(&self) -> Self {
        ResultListPool::new(self.get())
    }
}

impl PartialEq for ResultListPool {
    fn eq(&self, other: &Self) -> bool {
        self.get() == other.get()
    }
}

impl Eq for ResultListPool {}
