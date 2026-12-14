//! What a heuristic reads off the battle each tick: live units with their table stats.

use std::collections::HashMap;
use std::sync::Arc;

use crsim_core::battle::r#match::ladder_match::LadderWorld;
use crsim_core::battle::unit::battle_world::Slot;
use crsim_core::battle::unit::unit_data::UnitData;

use crate::game::Game;

#[derive(Clone, Debug)]
pub struct Unit {
    pub side: i32,
    pub x: i32,
    pub y: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub data: Arc<UnitData>,
}

impl Unit {
    /// Remaining hit points on the table's base scale, which card stats use (live hp is level-scaled).
    pub fn base_hp(&self) -> i32 {
        (self.data.hitpoints as i64 * self.hp as i64 / self.max_hp.max(1) as i64) as i32
    }

    pub fn dist2(&self, x: i32, y: i32) -> i64 {
        let (dx, dy) = ((self.x - x) as i64, (self.y - y) as i64);
        dx * dx + dy * dy
    }
}

/// Characters and non-tower buildings on the field (towers come from `Game::towers`).
pub fn units(game: &Game) -> Vec<Unit> {
    let w = &game.battle.world;
    w.live()
        .into_iter()
        .filter(|&e| matches!(w.slot(e), Slot::Character(_)))
        .filter_map(|e| {
            let entity = w.world_entity(e)?;
            let (hp, max_hp) = entity.hit_points.as_ref().map_or((0, 1), |h| (h.hit_points, h.maximum));
            let (x, y) = (entity.view.x, entity.view.y);
            Some(Unit { side: entity.side(), x, y, hp, max_hp, data: entity.data.clone() })
        })
        .filter(|u| u.hp > 0)
        .collect()
}

/// Milli-elixir per unit name, from both decks: card cost split over the units it deploys.
pub fn unit_values(game: &Game) -> HashMap<String, i64> {
    let records = game.battle.world.records();
    let mut values = HashMap::new();
    for side in 0..2 {
        for card in game.side(side).deck() {
            let Ok(deploy) = records.card(&card.name) else { continue };
            if let Some(unit) = &deploy.unit {
                values.insert(unit.name.clone(), card.cost as i64 * 1000 / deploy.count.max(1) as i64);
            }
        }
    }
    values
}

/// A unit's milli-elixir worth; units no deck card deploys directly (death spawns) count half an elixir.
pub fn value_of(values: &HashMap<String, i64>, unit: &Unit) -> i64 {
    values.get(&unit.data.name).copied().unwrap_or(500)
}
