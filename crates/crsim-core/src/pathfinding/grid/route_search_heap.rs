//! The route search's open-node heap, ordered by the search's live priority array. Insertion swaps
//! only on a strictly lower priority; removal looks at the right child before the left one.
//! The heap does not own the priority array; every ordering call takes it as `priority`.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteSearchHeap {
    nodes: Vec<i32>,
    size: i32,
}

impl RouteSearchHeap {
    pub fn new(capacity: i32) -> Self {
        RouteSearchHeap {
            nodes: vec![0; capacity.max(1) as usize],
            size: 0,
        }
    }

    pub fn clear(&mut self) {
        self.size = 0;
    }

    pub fn size(&self) -> i32 {
        self.size
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    pub fn peek(&self) -> i32 {
        self.nodes[0]
    }

    pub fn append(&mut self, node: i32) {
        if self.size as usize == self.nodes.len() {
            let grown = self.nodes.len() * 2;
            self.nodes.resize(grown, 0);
        }
        self.nodes[self.size as usize] = node;
        self.size += 1;
    }

    pub fn add(&mut self, priority: &[i32], node: i32) {
        self.append(node);
        self.sift_up(priority, self.size - 1);
    }

    /// Equal priorities do not swap, which keeps the arrival order of ties.
    pub fn sift_up(&mut self, priority: &[i32], index: i32) {
        let mut i = index as usize;
        while i > 0 {
            let parent = (i - 1) / 2;
            if priority[self.nodes[i] as usize] >= priority[self.nodes[parent] as usize] {
                break;
            }
            self.nodes.swap(parent, i);
            i = parent;
        }
    }

    /// Panics when the node is not in the heap.
    pub fn index_of(&self, node: i32) -> i32 {
        for i in 0..self.size {
            if self.nodes[i as usize] == node {
                return i;
            }
        }
        panic!("Node {node} is not in the heap");
    }

    pub fn pop(&mut self, priority: &[i32]) -> i32 {
        let top = self.nodes[0];
        self.size -= 1;
        let last = self.nodes[self.size as usize];
        if self.size > 0 {
            self.nodes[0] = last;
            self.sift_down(priority);
        }
        top
    }

    /// Right child first: of two children tied below the parent, the right one is promoted.
    fn sift_down(&mut self, priority: &[i32]) {
        let size = self.size as usize;
        let mut i = 0usize;
        loop {
            let mut best = i;
            let right = 2 * i + 2;
            let left = 2 * i + 1;
            if right < size
                && priority[self.nodes[best] as usize] > priority[self.nodes[right] as usize]
            {
                best = right;
            }
            if left < size
                && priority[self.nodes[best] as usize] > priority[self.nodes[left] as usize]
            {
                best = left;
            }
            if best == i {
                return;
            }
            self.nodes.swap(i, best);
            i = best;
        }
    }

    /// The node ids in heap order, as a fresh vector; for tests and diagnostics.
    pub fn nodes(&self) -> Vec<i32> {
        self.nodes[..self.size as usize].to_vec()
    }
}
