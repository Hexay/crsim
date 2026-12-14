//! A champion-ability use: its gates in order, the payment and the broadcast to the king's
//! champion runs. A final utility class of statics: module-level fns.

use crate::battle::action::action_holder;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::champion_controller::{self, ChampionController};
use crate::battle::unit::character_entity::TARGETING_SLOT;
use crate::battle::unit::king_elixir;
use crate::battle::unit::tower_entity;
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::grid_entities::EntityRef;

pub const OK: i32 = 0;
pub const NOT_CHAMPION: i32 = 8;
pub const CLONE: i32 = 0xa;
pub const KING_GONE: i32 = 0x3ec;
pub const COOLDOWN: i32 = 0x3ed;
pub const NO_CHAMPION: i32 = 0x3ee;
pub const PENDING: i32 = 0x3f1;
pub const FROZEN: i32 = 0x3f3;
pub const DISABLED: i32 = 0x3f5;
pub const NO_CHARGES: i32 = 0x3f6;
pub const ELIXIR: i32 = 0x41a;
const CAN_EXECUTE_ABILITY_FROZEN: bool = true;

/// An ability command's outcome.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub code: i32,
    pub elixir_before: i32,
    pub elixir_after: i32,
    pub requested: Vec<EntityRef>,
}

/// `world.kingTower(side)`, which the commands dereference without a check.
fn king_of(w: &mut BattleWorld, side: i32) -> EntityRef {
    w.king_tower(side).expect("the side's king tower")
}

fn slot(w: &BattleWorld, king: EntityRef, n: i32) -> &ChampionController {
    tower_entity::champion_slot(w, king, n).expect("the king's champion slots")
}

pub fn run(w: &mut BattleWorld, side: i32, named: EntityRef) -> Outcome {
    let king = king_of(w, side);
    let before = w.elixir(side);
    let code = gates(w, king, side, named, 0);
    if code != OK {
        return Outcome { code, elixir_before: before, elixir_after: before, requested: Vec::new() };
    }
    let unit = find(w, side, named).expect("a unit past the gates");
    let data = w.ch(unit).entity.data.clone();
    let cost = data.ability.as_ref().expect("a champion's ability").mana_cost;
    if cost >= 1 {
        w.king_elixir_spend(side, cost * king_elixir::SCALE);
    }
    action_holder::holder_mut(w, king);
    action_holder::ability_paid(w, king, unit);
    // The runs heard it from the last to the first: the second slot, then the first.
    let mut requested = Vec::new();
    for n in (1..=2).rev() {
        let slot = slot(w, king, n);
        if slot.champion.as_ref().is_some_and(|c| c.name == data.name) {
            requested.extend(champion_controller::champions(slot));
        }
    }
    let after = w.elixir(side);
    Outcome { code: OK, elixir_before: before, elixir_after: after, requested }
}

pub fn run_by_id(w: &mut BattleWorld, side: i32, object_id: i32) -> Outcome {
    let found = w.holder.entities().iter().copied().find(|&e| w.base_id(e) == object_id);
    if let Some(entity) = found
        && w.as_ch(entity).is_some()
    {
        return run(w, side, entity);
    }
    let before = w.elixir(side);
    let king = king_of(w, side);
    let code = if HitPoints::alive_of(w.tower(king).entity.hit_points.as_ref()) {
        NO_CHAMPION
    } else {
        KING_GONE
    };
    Outcome { code, elixir_before: before, elixir_after: before, requested: Vec::new() }
}

pub fn try_gates(w: &mut BattleWorld, side: i32, named: EntityRef, promised: i32) -> i32 {
    let king = king_of(w, side);
    gates(w, king, side, named, promised)
}

/// `&mut` because `wholeElixir` reads the match through the world.
fn gates(w: &mut BattleWorld, king: EntityRef, side: i32, named: EntityRef, set_aside: i32) -> i32 {
    if !HitPoints::alive_of(w.tower(king).entity.hit_points.as_ref()) {
        return KING_GONE;
    }
    let Some(unit) = find(w, side, named) else {
        return NO_CHAMPION;
    };
    let mut found = None;
    let mut n = 1;
    while n <= 2 && found.is_none() {
        if champion_controller::follows(w, slot(w, king, n), unit) {
            found = Some(n);
        }
        n += 1;
    }
    let Some(n) = found else {
        return NO_CHAMPION;
    };
    let (cooldown_ms, charges) = {
        let s = slot(w, king, n);
        (s.cooldown_ms, s.charges)
    };
    if cooldown_ms > 0 {
        return COOLDOWN;
    }
    if charges == 0 {
        return NO_CHARGES;
    }
    let c = w.ch(unit);
    let Some(ability) = c.entity.data.ability.as_ref().filter(|a| a.champion) else {
        return NOT_CHAMPION;
    };
    let mana_cost = ability.mana_cost;
    if c.ability_pending() {
        return PENDING;
    }
    if c.clone {
        return CLONE;
    }
    if !CAN_EXECUTE_ABILITY_FROZEN && !c.entity.base.is_active(TARGETING_SLOT) {
        return FROZEN;
    }
    if (c.entity.view.flags & c.entity.view.flag_bits.ability_disabled()) != 0 {
        return DISABLED;
    }
    if (w.whole_elixir(side) - set_aside).max(0) < mana_cost {
        return ELIXIR;
    }
    OK
}

fn find(w: &BattleWorld, side: i32, named: EntityRef) -> Option<EntityRef> {
    let live = w.holder.entities();
    if live.contains(&named) {
        return Some(named);
    }
    let n = w.ch(named);
    for &entity in live {
        if let Some(unit) = w.as_ch(entity)
            && unit.entity.side() == side
            && unit.entity.data.name == n.entity.data.name
            && unit.deploy_index == n.deploy_index
        {
            return Some(entity);
        }
    }
    None
}
