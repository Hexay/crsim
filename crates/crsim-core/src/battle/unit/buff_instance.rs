//! One buff listed on an entity: its row, time left, level, source and parent. The constructor,
//! `finished` and `applied_by` read other entities and are free fns; the rest are methods.

use std::sync::Arc;

use crate::battle::battle_entity::BattleEntities;
use crate::battle::spawn::spawn_host;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

use super::buff_data::BuffData;

/// The time of an instance that never runs out.
pub const FOREVER: i32 = -1;

/// No Default: BuffData has none, and an instance is never taken out of its list.
#[derive(Clone, Debug)]
pub struct BuffInstance {
    pub key: String,
    pub buff: Arc<BuffData>,
    pub remaining: i32,
    pub total: i32,
    pub hit_counter: i32,
    pub packed_level: i32,
    /// A SpawnHost; None once it has left the battle.
    pub source: Option<EntityRef>,
    pub side: i32,
    pub cast_id: i32,
    pub source_launcher_id: i32,
    pub parent: Option<EntityRef>,
    pub spawn_timer: i32,
    pub spawn_wave_made: i32,
    pub spawns_left: i32,
    /// Client 17.456: ms the level is held against a lower refresh (`refresh`).
    pub level_hold: i32,
    /// Client 17.456: owner id of the projectile that last set or held the level (`refresh`).
    pub level_launcher: i32,
}

pub fn new(
    w: &BattleWorld,
    key: String,
    buff: Arc<BuffData>,
    time: i32,
    packed_level: i32,
    source: Option<EntityRef>,
    side: i32,
) -> BuffInstance {
    new_with_parent(w, key, buff, time, packed_level, source, side, None)
}

#[allow(clippy::too_many_arguments)]
pub fn new_with_parent(
    w: &BattleWorld,
    key: String,
    buff: Arc<BuffData>,
    time: i32,
    packed_level: i32,
    source: Option<EntityRef>,
    side: i32,
    parent: Option<EntityRef>,
) -> BuffInstance {
    let mut cast_id = -1;
    if buff.cast_id_specific_buff
        && let Some(source) = source
    {
        cast_id = spawn_host::cast_id(w, source);
    }
    let mut source_launcher_id = -1;
    if let Some(source) = source
        && let Some(projectile) = w.as_proj(source)
        && let Some(owner) = projectile.owner
    {
        source_launcher_id = w.base_id(owner);
    }
    let parent = if buff.enable_stacking { parent } else { None };
    let spawn_timer = buff.spawn_start_time_ms;
    let spawns_left = buff.spawn_limit;
    let level_launcher = source.and_then(|s| w.as_proj(s)).map_or(-1, |p| p.owner_id);
    BuffInstance {
        key,
        buff,
        remaining: time,
        total: time,
        hit_counter: 0,
        packed_level,
        source,
        side,
        cast_id,
        source_launcher_id,
        parent,
        spawn_timer,
        spawn_wave_made: 0,
        spawns_left,
        level_hold: time,
        level_launcher,
    }
}

/// Takes the instance's parent and remaining time: the parent's removal test takes `&mut` the world.
pub fn finished(w: &mut BattleWorld, parent: Option<EntityRef>, remaining: i32) -> bool {
    if let Some(parent) = parent
        && w.is_removable(parent)
    {
        return true;
    }
    remaining == 0
}

pub fn applied_by(w: &BattleWorld, buff: &BuffInstance, id: i32) -> bool {
    buff.source.is_some_and(|s| w.base_id(s) == id)
        || buff.source_launcher_id != -1 && buff.source_launcher_id == id
}

impl BuffInstance {
    /// A copy under a new key, as a clone takes its original's buffs.
    pub fn copy(&self, key: String) -> BuffInstance {
        // The constructor's cast id and launcher id are overwritten below, and the parent was
        // already kept only for a stacking row, so the struct copy matches `new(.., parent)`.
        let mut copy = BuffInstance {
            key,
            buff: self.buff.clone(),
            remaining: self.remaining,
            total: self.remaining,
            hit_counter: 0,
            packed_level: self.packed_level,
            source: self.source,
            side: self.side,
            cast_id: -1,
            source_launcher_id: -1,
            parent: if self.buff.enable_stacking { self.parent } else { None },
            spawn_timer: self.buff.spawn_start_time_ms,
            spawn_wave_made: 0,
            spawns_left: self.buff.spawn_limit,
            level_hold: self.level_hold,
            level_launcher: self.level_launcher,
        };
        copy.total = self.total;
        copy.hit_counter = self.hit_counter;
        copy.source_launcher_id = self.source_launcher_id;
        copy.cast_id = self.cast_id;
        if self.buff.spawn_object.is_some() {
            copy.spawn_wave_made = self.spawn_wave_made;
            copy.spawn_timer = self.spawn_timer;
            copy.spawns_left = self.spawns_left;
        }
        copy
    }

    pub fn forget_parent(&mut self) {
        self.parent = None;
    }

    /// `lowers_after_hold` (client 17.456): a lower level replaces the held one once the last
    /// refresh at the held level is a refresh's time old, and at once when `launcher` (the
    /// refreshing projectile's owner id) last set or held the level.
    pub fn refresh(&mut self, time: i32, packed_level: i32, lowers_after_hold: bool, launcher: i32) {
        if time > self.remaining && self.remaining != FOREVER {
            self.total += time - self.remaining;
            self.remaining = time;
        }
        let (held, offered) = (self.packed_level as i8, packed_level as i8);
        let relaunched = lowers_after_hold && launcher > 0 && launcher == self.level_launcher;
        if held < offered || (lowers_after_hold && offered < held && (self.level_hold == 0 || relaunched)) {
            self.packed_level = packed_level;
            self.level_hold = time;
            self.level_launcher = launcher;
        } else if held == offered {
            self.level_hold = time;
            self.level_launcher = launcher;
        }
    }

    pub fn asks_life_condition(&self) -> bool {
        self.remaining != FOREVER && self.remaining != 0
    }

    pub fn expire(&mut self) {
        self.remaining = 0;
    }

    pub fn step(&mut self, step_ms: i32) {
        if self.remaining != FOREVER {
            self.remaining = self.remaining.max(step_ms) - step_ms;
        }
        if self.level_hold > 0 {
            self.level_hold = (self.level_hold - step_ms).max(0);
        }
    }

    pub fn count_hit(&mut self, step_ms: i32) -> i32 {
        let frequency = self.buff.hit_frequency.max(0);
        let once = frequency < 1 || self.buff.hit_frequency < 0;
        if frequency <= 0 && self.buff.hit_frequency >= 0 {
            return 0;
        }
        self.hit_counter += 1;
        if self.hit_counter == 1 && once {
            return 1000;
        }
        if self.hit_counter < frequency / step_ms || once {
            return 0;
        }
        self.hit_counter = 0;
        frequency
    }

    pub fn follow_source(&mut self, age_ms: i32, step_ms: i32) {
        let frequency = self.buff.hit_frequency.max(0);
        self.hit_counter = (if frequency == 0 { age_ms } else { age_ms % frequency }) / step_ms;
    }

    pub fn step_spawner(&mut self, spawn_rate: i32) -> bool {
        if self.buff.spawn_object.is_none() || self.buff.spawn_interval_ms < 1 || self.spawns_left < 1 {
            return false;
        }
        self.spawn_timer -= spawn_rate / 2;
        self.spawn_timer <= 0
    }

    pub fn spawner_fired(&mut self) {
        self.spawn_wave_made += 1;
        if self.buff.spawn_limit >= 1 {
            self.spawns_left -= 1;
        }
        let next = if self.spawn_wave_made < self.buff.spawn_number {
            self.buff.spawn_interval_ms
        } else {
            self.spawn_wave_made = 0;
            self.buff.spawn_pause_time_ms
        };
        self.spawn_timer = if self.spawn_timer + next > 1 { self.spawn_timer + next } else { 1 };
    }

    pub fn forget_source(&mut self) {
        self.source = None;
    }
}
