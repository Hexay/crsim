//! The battle's target locks: which object holds a claim on which target, per channel. Owners and
//! targets are entity ids (the post-pass grants in target id order).

use std::collections::BTreeMap;

const NO_TIMEOUT: i32 = -1;
const STEP_MS: i32 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Request {
    owner: i32,
    target: i32,
    priority: i32,
    flags: i32,
    timeout: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Lock {
    target: i32,
    owner: i32,
    channel: i32,
    flags: i32,
    timeout: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Release {
    target: i32,
    owner: i32,
    channel: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetLocks {
    requests: Vec<Vec<Request>>,
    held: Vec<Lock>,
    releases: Vec<Release>,
}

impl Default for TargetLocks {
    fn default() -> Self {
        Self::new()
    }
}

impl TargetLocks {
    pub const CHANNELS: i32 = 2;

    pub fn new() -> Self {
        let mut requests = Vec::new();
        for _ in 0..Self::CHANNELS {
            requests.push(Vec::new());
        }
        TargetLocks {
            requests,
            held: Vec::new(),
            releases: Vec::new(),
        }
    }

    /// Files a request for the next post-pass; a locked target answers only its holder under
    /// flag bit 1.
    pub fn request(&mut self, owner: i32, target: i32, channel: i32, priority: i32, flags: i32) -> bool {
        for lock in &self.held {
            if lock.target == target && lock.channel == channel {
                return (flags & 2) != 0 && lock.owner == owner;
            }
        }
        self.requests[channel as usize].push(Request {
            owner,
            target,
            priority,
            flags,
            timeout: NO_TIMEOUT,
        });
        true
    }

    /// libg LockManager_request 0x13044c8 with a timeout: a held lock refreshes its holder's timeout and refuses
    /// any other owner; otherwise the request waits for the post-pass.
    pub fn request_timed(&mut self, owner: i32, target: i32, channel: i32, priority: i32, timeout_ms: i32) -> bool {
        if let Some(lock) = self.held.iter_mut().find(|l| l.target == target && l.channel == channel) {
            if lock.owner != owner {
                return false;
            }
            lock.timeout = timeout_ms;
            return true;
        }
        self.requests[channel as usize].push(Request {
            owner,
            target,
            priority,
            flags: 0,
            timeout: timeout_ms,
        });
        true
    }

    pub fn claim(&self, owner: i32, target: i32, channel: i32) -> bool {
        for lock in &self.held {
            if lock.target == target && lock.owner == owner && lock.channel == channel {
                return true;
            }
        }
        false
    }

    pub fn held_by_other(&self, owner: i32, target: i32, channel: i32) -> bool {
        for lock in &self.held {
            if lock.target == target && lock.owner != owner && lock.channel == channel {
                return true;
            }
        }
        false
    }

    /// Queues a release for the next pre-pass.
    pub fn release(&mut self, owner: i32, target: i32, channel: i32) {
        self.releases.push(Release {
            target,
            owner,
            channel,
        });
    }

    /// Runs the timeouts, drops the locks of the dead (unless flag bit 0 keeps them), then acts
    /// on the queued releases.
    pub fn pre_pass(&mut self, mut alive: impl FnMut(i32) -> bool) {
        for i in 0..self.held.len() {
            let lock = self.held[i];
            if lock.timeout < 0 {
                continue;
            }
            let before = lock.timeout;
            self.held[i].timeout = before - STEP_MS;
            if before <= STEP_MS {
                self.release(lock.owner, lock.target, lock.channel);
            }
        }
        self.held
            .retain(|lock| (lock.flags & 1) != 0 || (alive(lock.target) && alive(lock.owner)));
        if !self.held.is_empty() {
            for release in &self.releases {
                for i in 0..self.held.len() {
                    let lock = self.held[i];
                    if lock.target == release.target && lock.channel == release.channel {
                        if lock.owner == release.owner {
                            self.held.remove(i);
                        }
                        break;
                    }
                }
            }
        }
        self.releases.clear();
    }

    /// Grants, per channel and target, the highest priority request (the first of equals), then
    /// forgets every request.
    pub fn post_pass(&mut self) {
        for channel in 0..Self::CHANNELS {
            let mut best: BTreeMap<i32, Request> = BTreeMap::new();
            for request in &self.requests[channel as usize] {
                let current = best.get(&request.target);
                if current.map_or(-1, |c| c.priority) >= request.priority {
                    continue;
                }
                best.insert(request.target, *request);
            }
            for request in best.values() {
                self.held.push(Lock {
                    target: request.target,
                    owner: request.owner,
                    channel,
                    flags: request.flags,
                    timeout: request.timeout,
                });
            }
        }
        for channel in &mut self.requests {
            channel.clear();
        }
    }
}
