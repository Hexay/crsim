//! The candidate lists a chain's queries reuse instead of allocating two per query.

use std::fmt;

use crate::pathfinding::grid_entities::EntityRef;

/// Storage only: every list is cleared when taken, so a fork starts empty and any two compare equal.
#[derive(Default)]
pub struct SpareLists(Vec<Vec<EntityRef>>);

impl SpareLists {
    pub fn take(&mut self) -> Vec<EntityRef> {
        let mut list = self.0.pop().unwrap_or_default();
        list.clear();
        list
    }

    pub fn give(&mut self, mut list: Vec<EntityRef>) {
        list.clear();
        self.0.push(list);
    }
}

impl Clone for SpareLists {
    fn clone(&self) -> Self {
        SpareLists::default()
    }
}

impl PartialEq for SpareLists {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for SpareLists {}

impl fmt::Debug for SpareLists {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SpareLists")
    }
}
