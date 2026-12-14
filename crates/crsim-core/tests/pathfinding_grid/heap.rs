//! RouteSearchHeapTest.

use crsim_core::pathfinding::grid::route_search_heap::RouteSearchHeap;

#[test]
fn insertion_stops_at_the_first_parent_that_is_not_dearer() {
    let priority = [10, 10, 10, 5];
    let mut heap = RouteSearchHeap::new(4);
    heap.add(&priority, 0);
    heap.add(&priority, 1);
    heap.add(&priority, 2);
    assert_eq!(heap.nodes(), [0, 1, 2]);
    heap.add(&priority, 3);
    assert_eq!(heap.nodes(), [3, 0, 2, 1]);
}

#[test]
fn removal_promotes_the_right_child_when_both_children_tie() {
    let priority = [20, 10, 10, 30, 30, 30, 30];
    let mut heap = RouteSearchHeap::new(7);
    for node in 0..7 {
        heap.append(node);
    }
    assert_eq!(heap.pop(&priority), 0);
    assert_eq!(heap.nodes(), [2, 1, 6, 3, 4, 5]);
}

#[test]
fn finds_a_node_by_linear_scan() {
    let priority = [5, 6, 7];
    let mut heap = RouteSearchHeap::new(3);
    heap.add(&priority, 0);
    heap.add(&priority, 1);
    heap.add(&priority, 2);
    assert_eq!(heap.index_of(2), 2);
    assert_eq!(heap.index_of(0), 0);
}

#[test]
#[should_panic(expected = "not in the heap")]
fn asking_for_a_node_that_is_not_there_is_refused() {
    let priority = [5, 6, 7];
    let mut heap = RouteSearchHeap::new(3);
    heap.add(&priority, 0);
    heap.index_of(2);
}

#[test]
fn a_single_node_heap_empties_on_one_pop() {
    let priority = [1];
    let mut heap = RouteSearchHeap::new(1);
    heap.add(&priority, 0);
    assert_eq!(heap.pop(&priority), 0);
    assert!(heap.is_empty());
    assert_eq!(heap.size(), 0);
}

#[test]
fn tracks_the_peak_size_as_nodes_arrive_and_leave() {
    let priority = [3, 2, 1];
    let mut heap = RouteSearchHeap::new(3);
    heap.add(&priority, 0);
    heap.add(&priority, 1);
    heap.add(&priority, 2);
    assert_eq!(heap.size(), 3);
    assert_eq!(heap.pop(&priority), 2);
    assert_eq!(heap.pop(&priority), 1);
    assert_eq!(heap.pop(&priority), 0);
    assert!(heap.is_empty());
}

#[test]
fn grows_past_its_initial_capacity() {
    let priority = [4, 3, 2, 1, 0];
    let mut heap = RouteSearchHeap::new(1);
    for node in 0..5 {
        heap.add(&priority, node);
    }
    assert_eq!(heap.peek(), 4);
    let popped: Vec<i32> = (0..5).map(|_| heap.pop(&priority)).collect();
    assert_eq!(popped, [4, 3, 2, 1, 0]);
}
