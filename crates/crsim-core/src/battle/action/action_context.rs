//! The blackboard a chain of actions shares: a main and a scratch board of integers by key, and
//! (client 17.456) object lists by key. Boards live in `w.contexts` and a run names one by
//! `ContextRef`; boards are not pooled.

use std::collections::BTreeMap;

use crate::pathfinding::grid_entities::EntityRef;

const FNV_OFFSET: i32 = 0x811c9dc5_u32 as i32;
const FNV_PRIME: i32 = 0x01000193;

/// A board's place in `BattleWorld.contexts`; never reused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContextRef(pub u32);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActionContext {
    main: BTreeMap<i32, i32>,
    scratch: BTreeMap<i32, i32>,
    lists: BTreeMap<i32, Vec<EntityRef>>,
}

/// A key's hash: FNV-1a 32 over the name's UTF-8 bytes, wrapping in i32 on purpose.
pub fn key(name: &str) -> i32 {
    let mut hash = FNV_OFFSET;
    for b in name.bytes() {
        hash = (hash ^ i32::from(b)).wrapping_mul(FNV_PRIME);
    }
    hash
}

impl ActionContext {
    pub fn write(&mut self, to_scratch: bool, key: i32, value: i32) {
        if to_scratch {
            self.scratch.insert(key, value);
        } else {
            self.main.insert(key, value);
        }
    }

    pub fn read_board(&self, from_scratch: bool, key: i32) -> Option<i32> {
        if from_scratch {
            self.scratch.get(&key).copied()
        } else {
            self.main.get(&key).copied()
        }
    }

    /// The main board's value, else the scratch board's.
    pub fn read(&self, key: i32) -> Option<i32> {
        self.main.get(&key).or_else(|| self.scratch.get(&key)).copied()
    }

    pub fn write_list(&mut self, key: i32, objects: Vec<EntityRef>) {
        self.lists.insert(key, objects);
    }

    /// Appends without a duplicate check, as libg's 0x155f60c does.
    pub fn push_listed(&mut self, key: i32, object: EntityRef) {
        self.lists.entry(key).or_default().push(object);
    }

    /// The objects listed under `key`; empty when nothing wrote it.
    pub fn list(&self, key: i32) -> &[EntityRef] {
        self.lists.get(&key).map_or(&[], Vec::as_slice)
    }
}
