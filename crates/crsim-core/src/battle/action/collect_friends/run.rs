//! CollectFriends' run: look, wait and claim, fire, and the gather that orders friends by
//! distance, through the owner's FriendCollecting.

use super::{Columns, CHANNEL};
use crate::battle::action::action_instance as ai;
use crate::battle::action::friend_collecting as host;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

const STEP_MS: i32 = 50;
const COOLING: i32 = 0;
const LOOKING: i32 = 1;
const WAITING: i32 = 2;
const FIRING: i32 = 3;

/// `CollectFriends.Run`; `host` is the owner (its FriendCollecting).
#[derive(Clone, Debug, Default)]
pub struct CollectFriendsRun {
    pub host: EntityRef,
    /// The enclosing action's columns, which the run reads.
    pub columns: Option<Columns>,
    pub state: i32,
    pub counter_ms: i32,
    pub buffed: Vec<i32>,
    pub requested: Vec<i32>,
}

impl CollectFriendsRun {
    pub fn new(host: EntityRef) -> Self {
        CollectFriendsRun {
            host,
            columns: None,
            state: LOOKING,
            counter_ms: 0,
            buffed: Vec::new(),
            requested: Vec::new(),
        }
    }

    fn columns(&self) -> &Columns {
        self.columns.as_ref().expect("a run made by its action")
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        self.forget_the_lost(w, holder, serial);
        match self.state {
            LOOKING => self.look(w, holder, serial),
            COOLING => {
                let rate = if host::no_attack(w, self.host) { 0 } else { STEP_MS };
                self.counter_ms -= host::hit_speed(w, self.host, rate);
                if self.counter_ms <= 0 {
                    self.state = LOOKING;
                }
            }
            WAITING => self.wait_and_claim(w, holder, serial),
            FIRING => self.fire(w, holder, serial),
            state => panic!("state {state}"),
        }
    }

    pub fn forget_the_lost(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {
        // The lock manager is asked for on every step, which makes it on the first.
        host::locks(w, self.host);
        let mut k = self.buffed.len();
        while k > 0 {
            k -= 1;
            if !host::found(w, self.host, self.buffed[k]) {
                let last = self.buffed.len() - 1;
                self.buffed[k] = self.buffed[last];
                self.buffed.remove(last);
            }
        }
    }

    pub fn look(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let distance = self.columns().distance_to_get_targets;
        let candidates = self.gather(w, holder, serial, distance, &[]);
        if candidates.is_empty() {
            return;
        }
        host::locks(w, self.host);
        for id in candidates {
            let priority = host::squared_distance(w, self.host, id) ^ i32::MAX;
            let owner = host::owner_id(w, self.host);
            if host::locks(w, self.host).request(owner, id, CHANNEL, priority, 0) {
                self.requested.push(id);
            }
        }
        if !self.requested.is_empty() && self.columns().use_ability {
            host::request_ability(w, self.host);
        }
        self.state = WAITING;
        self.counter_ms = self.columns().buff_delay_ms;
    }

    pub fn wait_and_claim(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if host::hit_speed(w, self.host, STEP_MS) >= 1 && !host::no_attack(w, self.host) {
            self.counter_ms -= STEP_MS;
        }
        if self.counter_ms > 0 {
            return;
        }
        host::locks(w, self.host);
        if let Some(id) = self.columns().on_buff_action {
            let action = ai::action(w, holder, serial).sibling(id);
            let owner = host::owner_id(w, self.host);
            host::schedule(w, self.host, owner, action);
        }
        let distance = self.columns().distance_to_buff;
        let requested = self.requested.clone();
        let candidates = self.gather(w, holder, serial, distance, &requested);
        // A remembered friend no longer gathered is released, from the last down.
        let mut k = self.requested.len();
        while k > 0 {
            k -= 1;
            let id = self.requested[k];
            if candidates.contains(&id) {
                continue;
            }
            let owner = host::owner_id(w, self.host);
            host::locks(w, self.host).release(owner, id, CHANNEL);
            self.requested.remove(k);
        }
        let mut going = false;
        for id in candidates {
            let owner = host::owner_id(w, self.host);
            if host::locks(w, self.host).claim(owner, id, CHANNEL) {
                going = true;
                continue;
            }
            let priority = host::squared_distance(w, self.host, id) ^ i32::MAX;
            let owner = host::owner_id(w, self.host);
            if host::locks(w, self.host).request(owner, id, CHANNEL, priority, 2) {
                self.requested.push(id);
                going = true;
            } else if let Some(at) = self.requested.iter().position(|&r| r == id) {
                self.requested.remove(at);
            }
        }
        if going {
            self.state = FIRING;
        } else {
            self.state = COOLING;
            self.counter_ms = self.columns().cooldown_ms;
        }
    }

    pub fn fire(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        host::locks(w, self.host);
        for id in self.requested.clone() {
            let owner = host::owner_id(w, self.host);
            if !host::locks(w, self.host).claim(owner, id, CHANNEL) {
                continue;
            }
            if let Some(buff) = self.columns().on_target_buff_action {
                let action = ai::action(w, holder, serial).sibling(buff);
                host::schedule(w, self.host, id, action);
            }
            let projectile = self.columns().projectile.clone();
            host::launch(w, self.host, &projectile, id);
            self.buffed.push(id);
        }
        self.requested.clear();
        self.state = COOLING;
        self.counter_ms = self.columns().cooldown_ms;
    }

    pub fn gather(
        &mut self,
        w: &mut BattleWorld,
        _holder: EntityRef,
        _serial: u32,
        radius: i32,
        offered_again: &[i32],
    ) -> Vec<i32> {
        let mut out = Vec::new();
        let mut room = self.columns().max_friendly_troops - self.buffed.len() as i32;
        if room < 1 {
            return out;
        }
        let filter = self.columns().target_filter.clone();
        let listed = host::query(w, self.host, radius, &filter);
        self.offer(w, &listed, &mut out, room);
        room = self.columns().max_friendly_troops - self.buffed.len() as i32;
        if room > out.len() as i32 {
            let mut again = Vec::new();
            for &id in offered_again {
                if host::found(w, self.host, id) && !out.contains(&id) {
                    again.push(id);
                }
            }
            self.offer(w, &again, &mut out, room);
        }
        out
    }

    pub fn offer(&mut self, w: &mut BattleWorld, listed: &[i32], out: &mut Vec<i32>, room: i32) {
        for &id in listed {
            if id == host::owner_id(w, self.host) || self.buffed.contains(&id) {
                continue;
            }
            let owner = host::owner_id(w, self.host);
            if host::locks(w, self.host).held_by_other(owner, id, CHANNEL) {
                continue;
            }
            self.insert(w, out, room, id);
        }
    }

    pub fn insert(&mut self, w: &mut BattleWorld, out: &mut Vec<i32>, room: i32, id: i32) {
        let d = host::squared_distance(w, self.host, id);
        let unbuff = self.columns().distance_to_unbuff;
        if unbuff != 0 && d > unbuff * unbuff {
            return;
        }
        for k in 0..out.len() {
            if d < host::squared_distance(w, self.host, out[k]) {
                out.insert(k, id);
                cut(out, room);
                return;
            }
        }
        if (out.len() as i32) < room {
            out.push(id);
        }
        cut(out, room);
    }
}

pub fn cut(out: &mut Vec<i32>, room: i32) {
    while out.len() as i32 > room {
        out.pop();
    }
}
