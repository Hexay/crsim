//! Card stats and matchups derived from the tables, so any opponent card can be answered.
//! All numbers are on the tables' base (level 1) scale; see `Unit::base_hp`.

use std::sync::Arc;

use crsim_core::battle::unit::unit_data::UnitData;

use crate::game::Game;
use crate::perception::Unit;

/// Range from which a troop counts as ranged support.
pub const RANGED: i32 = 3000;

#[derive(Clone, Debug)]
pub enum Kind {
    Troop { unit: Arc<UnitData>, count: i32 },
    Spell { damage: i32, radius: i32 },
}

#[derive(Clone, Debug)]
pub struct CardInfo {
    pub slot: i32,
    pub name: String,
    pub cost: i32,
    pub kind: Kind,
}

impl CardInfo {
    pub fn troop(&self) -> Option<&Arc<UnitData>> {
        match &self.kind {
            Kind::Troop { unit, .. } => Some(unit),
            Kind::Spell { .. } => None,
        }
    }

    pub fn win_condition(&self) -> bool {
        self.troop().is_some_and(|u| u.target_only_buildings)
    }

    pub fn ranged(&self) -> bool {
        self.troop().is_some_and(|u| u.range >= RANGED)
    }
}

/// The playable hand of `side`, one entry per filled, non-pending slot.
pub fn hand(game: &Game, side: i32) -> Vec<CardInfo> {
    (0..4).filter_map(|slot| info(game, side, slot)).collect()
}

fn info(game: &Game, side: i32, slot: i32) -> Option<CardInfo> {
    game.playable(side, slot)?;
    deck_card(game, side, game.hand(side)[slot as usize], slot)
}

/// A deck card's info; `slot` is the hand slot it is played from, -1 when unknown.
pub fn deck_card(game: &Game, side: i32, deck_index: i32, slot: i32) -> Option<CardInfo> {
    let card = game.card(side, deck_index);
    let records = game.battle.world.records();
    let deploy = records.card(&card.name).ok()?;
    let kind = match &deploy.unit {
        Some(unit) => Kind::Troop { unit: unit.clone(), count: deploy.count.max(1) },
        None => {
            let projectile = deploy.projectile.as_deref().and_then(|p| records.projectile(p).ok());
            let (damage, radius) = projectile.map_or((0, deploy.radius), |p| (p.damage, p.radius.max(deploy.radius)));
            let waves = deploy.projectile_waves.max(1) * deploy.multiple_projectiles.max(1);
            Kind::Spell { damage: damage * waves, radius }
        }
    };
    Some(CardInfo { slot, name: card.name.clone(), cost: card.cost, kind })
}

pub fn can_hit(attacker: &UnitData, target: &UnitData) -> bool {
    !attacker.target_only_buildings && if target.air { attacker.attacks_air } else { attacker.attacks_ground }
}

/// Damage per hit: ranged units carry it on their projectile (`unit.damage` is 0 for Archer, Minions, ...).
pub fn hit_damage(unit: &UnitData) -> i64 {
    match &unit.projectile {
        Some(p) if unit.damage == 0 => p.damage as i64 * unit.multiple_projectiles.max(1) as i64,
        _ => unit.damage as i64,
    }
}

pub fn splashes(unit: &UnitData) -> bool {
    unit.area_damage_radius > 0 || (unit.damage == 0 && unit.projectile.as_ref().is_some_and(|p| p.radius > 0))
}

pub fn dps(unit: &UnitData) -> i64 {
    hit_damage(unit) * 1000 / unit.hit_speed_ms.max(1) as i64
}

/// Base hit points of `threats` a troop card is expected to remove before it falls, per elixir, ×100.
/// Splash counts against every threat; single-target damage is spread over them.
pub fn counter_score(card: &CardInfo, threats: &[&Unit]) -> i64 {
    let Kind::Troop { unit, count } = &card.kind else { return 0 };
    let hittable: Vec<&&Unit> = threats.iter().filter(|t| can_hit(unit, &t.data)).collect();
    if hittable.is_empty() {
        return 0;
    }
    let threat_hp: i64 = hittable.iter().map(|t| t.base_hp() as i64).sum();
    let splash = splashes(unit);
    let mut our_dps = dps(unit) * *count as i64;
    if splash {
        our_dps *= hittable.len().min(4) as i64;
    }
    let their_dps: i64 = threats.iter().filter(|t| can_hit(&t.data, unit)).map(|t| dps(&t.data)).sum();
    let our_hp = unit.hitpoints as i64 * *count as i64;
    // Seconds ×1000 until our side of the trade falls; a threat that can't hit us leaves the full window.
    let survive_ms = if their_dps == 0 { 20_000 } else { (our_hp * 1000 / their_dps).min(20_000) };
    let removed = (our_dps * survive_ms / 1000).min(threat_hp);
    removed * 100 / card.cost.max(1) as i64
}

/// Base damage a spell deals to units within its radius of (x, y), capped per unit at its remaining hp.
pub fn spell_value(card: &CardInfo, enemies: &[&Unit], x: i32, y: i32) -> i64 {
    let Kind::Spell { damage, radius } = card.kind else { return 0 };
    let r2 = radius as i64 * radius as i64;
    enemies.iter().filter(|u| u.dist2(x, y) <= r2).map(|u| (damage.min(u.base_hp())) as i64).sum()
}
