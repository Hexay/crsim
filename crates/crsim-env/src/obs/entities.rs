//! The entity rows: the world entities the seat sees in holder order, then the projectiles and
//! areas newest first.

use std::collections::{HashMap, HashSet};

use crsim_core::pathfinding::combat::packed_level;
use crsim_core::battle::unit::battle_world::BattleWorld;
use crsim_core::battle::unit::character_entity as hiding;
use crsim_core::pathfinding::grid_entities::EntityRef;

use crate::buff_slots;
use crate::fault::env_error;
use crate::ladder::LadderEnv;
use crate::schema::*;
use crate::seat_ids::{KindTable, SeatIds};
use crate::seat_view::{self, Bars, TRAIL_NAMES_CARD};
use crate::vocab::Vocabulary;

impl LadderEnv {
    pub(super) fn entities(&mut self, o: &mut [i32], seat: i32) {
        let standard = self.standard.as_ref().expect("a battle");
        let w = &standard.world;
        let mut rows_writer = Writer {
            w,
            seat,
            tick: standard.battle.tick(),
            observation: self.observation,
            vocabulary: &self.shared.vocabulary,
            bars: &self.bars,
            ability_ran: &self.ability_ran,
            aim_hidden: &self.aim_hidden,
            seat_ids: &mut self.seat_ids,
            shown: &mut self.shown[seat as usize],
        };
        let list = w.holder.entities();
        let mut rows = 0;
        let mut overflow = 0;
        for &e in list {
            if w.as_we(e).is_none() {
                continue;
            }
            if rows == MAX_ENTITIES {
                overflow += i32::from(seat_view::sees(w, seat, e));
            } else if rows_writer.world(o, rows, e) {
                rows += 1;
            }
        }
        for &e in list.iter().rev() {
            if w.as_we(e).is_some() {
                continue;
            }
            if rows == MAX_ENTITIES {
                overflow += 1;
            } else {
                rows_writer.other(o, rows, e);
                rows += 1;
            }
        }
        o[H_ENTITY_COUNT] = rows as i32;
        o[H_ENTITY_OVERFLOW] = overflow;
    }
}

/// One seat's entity rows of one observation, over the env's parts the rows read and number.
struct Writer<'a> {
    w: &'a BattleWorld,
    seat: i32,
    tick: i32,
    observation: i32,
    vocabulary: &'a Vocabulary,
    bars: &'a Bars,
    ability_ran: &'a HashMap<i32, i32>,
    aim_hidden: &'a HashSet<EntityRef>,
    seat_ids: &'a mut SeatIds,
    shown: &'a mut KindTable<[i32; 3]>,
}

impl Writer<'_> {
    fn world(&mut self, o: &mut [i32], row: usize, e: EntityRef) -> bool {
        let (w, seat) = (self.w, self.seat);
        if !seat_view::sees(w, seat, e) {
            return false;
        }
        let at = HEADER_INTS + row * ENTITY_INTS;
        let o = &mut o[at..at + ENTITY_INTS];
        if seat_view::trail(w, seat, e) {
            self.trail(o, e);
            return true;
        }
        let world = w.we(e);
        let view = &world.view;
        let bits = &view.flag_bits;
        let tags = view.flags;
        let data = &world.data;
        let mut flags = 0;
        flags |= if view.alive { F_ALIVE } else { 0 };
        flags |= if data.air { F_AIR } else { 0 };
        flags |= if data.building { F_BUILDING } else { 0 };
        flags |= if data.king { F_KING } else { 0 };
        flags |= if tags & bits.no_move() != 0 { F_NO_MOVE } else { 0 };
        flags |= if tags & bits.no_attack() != 0 { F_NO_ATTACK } else { 0 };
        flags |= if tags & bits.charging() != 0 { F_CHARGED } else { 0 };
        let character = w.as_ch(e);
        if let Some(c) = character {
            flags |= if hiding::hidden(w, e) { F_HIDDEN } else { 0 };
            flags |= if c.invisible() { F_INVISIBLE } else { 0 };
            flags |= if hiding::underground(w, e) { F_UNDERGROUND } else { 0 };
            flags |= if c.clone { F_CLONE } else { 0 };
        } else if let Some(tower) = w.as_tower(e) {
            flags |= if tower.is_inactive() { 0 } else { F_AWAKE };
        }
        let id = w.base_id(e);
        let x = to_seat_x(seat, view.x);
        let y = to_seat_y(seat, view.y);
        let vocabulary = self.vocabulary;
        o[E_ID] = self.seat_ids.of(seat, id);
        o[E_KIND] = if w.as_tower(e).is_some() { KIND_TOWER } else { KIND_CHARACTER };
        o[E_SIDE] = relative(seat, world.side());
        o[E_ROW] = vocabulary.id(&data.name);
        o[E_X] = x;
        o[E_Y] = y;
        if let Some(points) = &world.hit_points {
            // The maximum is the row's at its level; the hit points and shield only where the bar shows.
            let bar = self.bars.shown(w, seat, e);
            o[E_HP] = if bar { points.hit_points } else { UNKNOWN };
            o[E_MAX_HP] = points.maximum;
            o[E_SHIELD] = if bar { points.shield } else { UNKNOWN };
        }
        o[E_STATE] = view.state;
        o[E_FLAGS] = flags;
        o[E_LEVEL] = world.level();
        self.moved(o, id, x, y);
        let targeting = &world.targeting;
        let target = targeting.reference.and_then(|r| w.entity_of_nullable(r));
        self.target(o, target);
        o[E_DEPLOY_MS] = if character.is_some() { view.deploy_countdown } else { 0 };
        o[E_ATTACK_MS] = targeting.attack_timer_ms;
        o[E_LOAD_MS] = targeting.load_timer_ms;
        let buffs = &world.buffs;
        o[E_SPEED_PERCENT] = buffs.speed(100);
        o[E_HIT_SPEED_PERCENT] = buffs.hit_speed(100);
        o[E_BUFF_COUNT] = buffs.items.len() as i32;
        let mut slots = [0usize; BUFF_SLOTS];
        let listed = buff_slots::fill(&buffs.items, &mut slots);
        for (b, &index) in slots.iter().enumerate() {
            let slot = E_BUFFS + 2 * b;
            if b < listed {
                let item = &buffs.items[index];
                o[slot] = vocabulary.buff_id(&item.buff.name);
                o[slot + 1] = item.remaining;
            } else {
                o[slot] = -1;
            }
        }
        o[E_ABILITY_TICKS] = self.ability_ran.get(&id).map_or(-1, |&ran| self.tick - ran);
        true
    }

    fn trail(&mut self, o: &mut [i32], e: EntityRef) {
        let (w, seat) = (self.w, self.seat);
        let world = w.we(e);
        let view = &world.view;
        let id = w.base_id(e);
        let x = to_seat_x(seat, view.x);
        let y = to_seat_y(seat, view.y);
        o[E_ID] = self.seat_ids.of(seat, id);
        o[E_KIND] = KIND_CHARACTER;
        o[E_SIDE] = relative(seat, world.side());
        o[E_ROW] = if TRAIL_NAMES_CARD { self.vocabulary.id(&world.data.name) } else { UNKNOWN };
        o[E_X] = x;
        o[E_Y] = y;
        o[E_HP] = UNKNOWN;
        o[E_MAX_HP] = UNKNOWN;
        o[E_SHIELD] = UNKNOWN;
        o[E_STATE] = view.state;
        o[E_FLAGS] = if view.alive { F_ALIVE } else { 0 } | F_HIDDEN | F_UNDERGROUND;
        o[E_LEVEL] = UNKNOWN;
        self.moved(o, id, x, y);
        o[E_TARGET] = NO_TARGET;
        for b in 0..BUFF_SLOTS {
            o[E_BUFFS + 2 * b] = -1;
        }
        o[E_ABILITY_TICKS] = -1;
    }

    /// The move since the seat's last observation, for an entity it was shown then.
    fn moved(&mut self, o: &mut [i32], id: i32, x: i32, y: i32) {
        let observation = self.observation;
        let shown = self.shown.slot(id);
        if shown[2] == observation - 1 {
            o[E_DX] = x - shown[0];
            o[E_DY] = y - shown[1];
        }
        *shown = [x, y, observation];
    }

    fn target(&mut self, o: &mut [i32], target: Option<EntityRef>) {
        let (w, seat) = (self.w, self.seat);
        let Some(target) = target.filter(|&t| seat_view::sees(w, seat, t)) else {
            o[E_TARGET] = NO_TARGET;
            return;
        };
        let view = &w.we(target).view;
        o[E_TARGET] = self.seat_ids.of(seat, w.base_id(target));
        o[E_TARGET_X] = to_seat_x(seat, view.x);
        o[E_TARGET_Y] = to_seat_y(seat, view.y);
    }

    fn other(&mut self, o: &mut [i32], row: usize, e: EntityRef) {
        let (w, seat) = (self.w, self.seat);
        let at = HEADER_INTS + row * ENTITY_INTS;
        let o = &mut o[at..at + ENTITY_INTS];
        let mut flags = F_ALIVE;
        let (kind, side, x, y, name) = if let Some(projectile) = w.as_proj(e) {
            o[E_LEVEL] = packed_level::level(projectile.packed_level);
            if projectile.side != seat && self.aim_hidden.contains(&e) {
                // An enemy spell launched from the king: nothing marks where it lands until it does.
                o[E_AIM_X] = UNKNOWN;
                o[E_AIM_Y] = UNKNOWN;
            } else {
                o[E_AIM_X] = to_seat_x(seat, projectile.aim_x);
                o[E_AIM_Y] = to_seat_y(seat, projectile.aim_y);
            }
            self.target(o, projectile.target);
            (KIND_PROJECTILE, projectile.side, projectile.x, projectile.y, &projectile.data.name)
        } else if let Some(area) = w.as_aoe(e) {
            flags |= if area.clone { F_CLONE } else { 0 };
            o[E_LEVEL] = packed_level::level(area.packed_level);
            o[E_TIME_LEFT_MS] = area.countdown;
            o[E_RADIUS] = area.radius();
            o[E_TARGET] = NO_TARGET;
            (KIND_AREA, area.side, area.x, area.y, &area.data.name)
        } else {
            env_error(format!("no encoding for an entity of {}", w.slot(e).class_name()))
        };
        let seat_x = to_seat_x(seat, x);
        let seat_y = to_seat_y(seat, y);
        let id = w.base_id(e);
        o[E_ID] = self.seat_ids.of(seat, id);
        o[E_KIND] = kind;
        o[E_SIDE] = relative(seat, side);
        o[E_ROW] = self.vocabulary.id(name);
        o[E_X] = seat_x;
        o[E_Y] = seat_y;
        o[E_STATE] = NO_STATE;
        o[E_FLAGS] = flags;
        self.moved(o, id, seat_x, seat_y);
        for b in 0..BUFF_SLOTS {
            o[E_BUFFS + 2 * b] = -1;
        }
        o[E_ABILITY_TICKS] = -1;
    }
}

fn relative(seat: i32, side: i32) -> i32 {
    if side == seat {
        0
    } else if side == 1 - seat {
        1
    } else {
        2
    }
}
