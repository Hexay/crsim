//! Whether a freshly searched route must replace the held one: only when the overlay change
//! touches either route, or either is empty. Nodes outside an overlay are ignored.

use crate::pathfinding::grid::route::Route;

pub fn overlay_change_affects_routes(
    current: &[i32],
    previous: &[i32],
    old_route: &Route,
    new_route: &Route,
) -> bool {
    if old_route.is_empty() || new_route.is_empty() {
        return true;
    }
    for index in 0..old_route.size() {
        let node = old_route.get(index);
        if outside(node, current, previous) {
            continue;
        }
        if previous[node as usize] != 0 {
            continue;
        }
        if current[node as usize] > 0 {
            return true;
        }
    }
    for index in 0..new_route.size() {
        let node = new_route.get(index);
        if outside(node, current, previous) {
            continue;
        }
        if previous[node as usize] < 1 || current[node as usize] != 0 {
            continue;
        }
        return true;
    }
    false
}

fn outside(node: i32, current: &[i32], previous: &[i32]) -> bool {
    node < 0 || node as usize >= previous.len() || node as usize >= current.len()
}
