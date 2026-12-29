//! A grid route of row-major cell ids stored destination first: element 0 is the goal and the last
//! element is the next waypoint, so following a route pops from the back.
//! `capacity` is the logical array length (it doubles when full); the backing Vec is grown to it only
//! when a node is written, and holds at least the live nodes, so empty routes allocate nothing.

use std::fmt;

const DEFAULT_CAPACITY: i32 = 16;

/// Equality and `hash_code` read the live elements only.
#[derive(Debug)]
pub struct Route {
    nodes: Vec<i32>,
    capacity: i32,
    size: i32,
}

impl Clone for Route {
    fn clone(&self) -> Self {
        Route { nodes: self.nodes.clone(), capacity: self.capacity, size: self.size }
    }

    /// Reuses this route's buffer: the targeting visit syncs a movement copy several times a step.
    fn clone_from(&mut self, source: &Self) {
        self.nodes.clone_from(&source.nodes);
        self.capacity = source.capacity;
        self.size = source.size;
    }
}

impl Default for Route {
    fn default() -> Self {
        Route::new()
    }
}

impl Route {
    pub fn new() -> Self {
        Route::with_capacity(DEFAULT_CAPACITY)
    }

    /// Panics on a negative capacity.
    pub fn with_capacity(initial_capacity: i32) -> Self {
        assert!(
            initial_capacity >= 0,
            "Negative capacity: {initial_capacity}"
        );
        Route {
            nodes: Vec::new(),
            capacity: initial_capacity.max(1),
            size: 0,
        }
    }

    /// Backs every slot of `capacity`.
    fn materialize(&mut self) {
        if self.nodes.len() < self.capacity as usize {
            self.nodes.resize(self.capacity as usize, 0);
        }
    }

    pub fn of(goal_first_nodes: &[i32]) -> Self {
        let len = i32::try_from(goal_first_nodes.len()).expect("route below i32::MAX");
        let mut route = Route::with_capacity(len.max(1));
        for &node in goal_first_nodes {
            route.add(node);
        }
        route
    }

    pub fn size(&self) -> i32 {
        self.size
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// The logical backing array's length, which the route fixtures compare.
    pub fn capacity(&self) -> usize {
        self.capacity as usize
    }

    /// Panics outside `0..size`.
    pub fn get(&self, index: i32) -> i32 {
        self.check_index(index);
        self.nodes[index as usize]
    }

    /// Panics on an empty route.
    pub fn last(&self) -> i32 {
        assert!(self.size != 0, "Route is empty");
        self.nodes[(self.size - 1) as usize]
    }

    pub fn set(&mut self, index: i32, node: i32) {
        self.check_index(index);
        self.nodes[index as usize] = node;
    }

    pub fn add(&mut self, node: i32) {
        if self.size == self.capacity {
            self.capacity *= 2;
        }
        if self.nodes.len() <= self.size as usize {
            self.materialize();
        }
        self.nodes[self.size as usize] = node;
        self.size += 1;
    }

    /// Panics on an empty route.
    pub fn pop(&mut self) -> i32 {
        assert!(self.size != 0, "Route is empty");
        self.size -= 1;
        self.nodes[self.size as usize]
    }

    pub fn clear(&mut self) {
        self.size = 0;
    }

    pub fn copy(&self) -> Route {
        let n = self.size as usize;
        Route { nodes: self.nodes[..n].to_vec(), capacity: self.size.max(1), size: self.size }
    }

    pub fn copy_from(&mut self, other: &Route) {
        let n = other.size as usize;
        if other.size > self.capacity {
            self.capacity = other.size;
            self.nodes.clear();
        }
        if self.nodes.len() < n {
            self.materialize();
        }
        self.nodes[..n].copy_from_slice(&other.nodes[..n]);
        self.size = other.size;
    }

    pub fn to_array(&self) -> Vec<i32> {
        self.nodes[..self.size as usize].to_vec()
    }

    /// Order-sensitive 31-multiplier hash over the live nodes, wrapping in i32.
    pub fn hash_code(&self) -> i32 {
        let mut hash: i32 = 1;
        for &node in &self.nodes[..self.size as usize] {
            hash = hash.wrapping_mul(31).wrapping_add(node);
        }
        hash
    }

    fn check_index(&self, index: i32) {
        assert!(
            index >= 0 && index < self.size,
            "Index {index} out of bounds for size {}",
            self.size
        );
    }
}

impl PartialEq for Route {
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size
            && self.nodes[..self.size as usize] == other.nodes[..other.size as usize]
    }
}

impl Eq for Route {}

impl fmt::Display for Route {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<String> = self.to_array().iter().map(i32::to_string).collect();
        write!(f, "Route(goalFirst=[{}])", parts.join(", "))
    }
}
