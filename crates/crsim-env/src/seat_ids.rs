//! Per seat, the ids its observation names entities by: 0, 1, 2, ... in the order of first sight.

use crsim_core::battle::battle_entity::IDS_PER_KIND;

/// Per seat and battle id kind (the id / IDS_PER_KIND), a battle id's slot within the kind; both
/// grown as ids come, never shrunk. A slot holds the seat's id plus 1, 0 for none given.
#[derive(Clone, Debug, Default)]
pub struct KindTable<T> {
    kinds: Vec<Vec<T>>,
}

impl<T: Copy + Default> KindTable<T> {
    pub fn slot(&mut self, battle_id: i32) -> &mut T {
        let kind = (battle_id / IDS_PER_KIND) as usize;
        let n = (battle_id % IDS_PER_KIND) as usize;
        if kind >= self.kinds.len() {
            self.kinds.resize_with(kind + 1, Vec::new);
        }
        let of = &mut self.kinds[kind];
        if n >= of.len() {
            let size = (n + 1).max(if of.is_empty() { 64 } else { of.len() * 2 });
            of.resize(size, T::default());
        }
        &mut of[n]
    }

    pub fn fill_default(&mut self) {
        for kind in &mut self.kinds {
            kind.fill(T::default());
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SeatIds {
    ids: [KindTable<i32>; 2],
    battle_ids: [Vec<i32>; 2],
}

impl SeatIds {
    pub fn clear(&mut self) {
        for seat in 0..2 {
            self.ids[seat].fill_default();
            self.battle_ids[seat].clear();
        }
    }

    /// The seat's id of a battle id, given now if the seat has not been shown it before.
    pub fn of(&mut self, seat: i32, battle_id: i32) -> i32 {
        let seat = seat as usize;
        let given = self.battle_ids[seat].len() as i32;
        let slot = self.ids[seat].slot(battle_id);
        if *slot == 0 {
            *slot = given + 1;
            self.battle_ids[seat].push(battle_id);
        }
        *slot - 1
    }

    pub fn battle_id(&self, seat: i32, id: i32) -> i32 {
        let ids = &self.battle_ids[seat as usize];
        if id >= 0 && (id as usize) < ids.len() { ids[id as usize] } else { -1 }
    }
}
