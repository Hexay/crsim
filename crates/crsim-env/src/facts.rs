//! What a player reads off a spell, troop or building card at a level, through the battle core's
//! row readers and level scaling (the env schema's spell and unit facts).

use std::sync::Arc;

use crsim_core::battle::data::battle_records::BattleRecords;
use crsim_core::battle::projectile::projectile_amounts;
use crsim_core::battle::projectile::projectile_data::ProjectileData;
use crsim_core::pathfinding::combat::packed_level;
use crsim_core::pathfinding::combat::level_scaling;
use crsim_core::pathfinding::combat::rarity_table::RarityTable;
use crsim_core::pathfinding::combat::scaling_globals::ScalingGlobals;
use crsim_core::pathfinding::combat::scaling_mode::ScalingMode;
use crsim_core::pathfinding::target::direct_hit;

use crate::fault;
use crate::ladder::Shared;

/// The card tables and the type of card each holds, in the schema's order.
pub const CARD_TABLES: [(&str, &str); 3] =
    [("spells_characters", "troop"), ("spells_buildings", "building"), ("spells_other", "spell")];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpellFacts {
    pub radius: i64,
    pub damage: i64,
    pub tower_damage: i64,
    pub hits_air: bool,
    pub hits_ground: bool,
    pub roll: i64,
    pub max_targets: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitFacts {
    pub unit: i32,
    pub range: i32,
    pub buildings_only: bool,
    pub building: bool,
    pub hitpoints: i32,
}

struct Reader {
    records: BattleRecords,
    level: i32,
    globals: ScalingGlobals,
}

/// A failure of the core's readers: the card is one it would refuse to play, left out.
type Read<T> = Result<T, String>;

fn read<T>(built: Result<T, impl std::fmt::Debug>) -> Read<T> {
    built.map_err(|f| format!("{f:?}"))
}

impl Reader {
    fn projectile(&self, name: &str) -> Read<(Arc<ProjectileData>, i64, i64)> {
        let data = read(self.records.projectile(name))?;
        let at = packed_level::from_level(self.level, &data.rarity);
        let damage = projectile_amounts::damage(&self.globals, &data, at);
        let tower = projectile_amounts::tower_damage(&self.globals, &data, at);
        Ok((data, i64::from(damage), i64::from(tower)))
    }

    fn scaled(&self, base: i32, rarity: &RarityTable, mode: ScalingMode) -> i32 {
        let at = packed_level::from_level(self.level, rarity);
        level_scaling::scale(&self.globals, base, at, mode, Some(rarity))
    }

    fn spell(&self, name: &str) -> Read<Option<SpellFacts>> {
        let card = read(self.records.card(name))?;
        if card.unit.is_some() {
            return Ok(None);
        }
        let mut radius = i64::from(card.radius);
        if let Some(projectile) = &card.projectile {
            let waves = i64::from(card.projectile_waves.max(1));
            let (mut data, mut damage, mut tower) = self.projectile(projectile)?;
            if data.spawn_character.is_some() {
                return Ok(None);
            }
            let mut roll = 0;
            if damage == 0
                && let Some(rolling) = data.spawn_projectile.clone()
            {
                (data, damage, tower) = self.projectile(&rolling)?;
                roll = i64::from(data.projectile_range);
                if radius == 0 {
                    radius = i64::from(data.projectile_radius);
                }
            }
            return Ok(Some(SpellFacts {
                radius: if radius != 0 { radius } else { i64::from(data.radius) },
                damage: damage * waves,
                tower_damage: tower * waves,
                hits_air: data.aoe_to_air,
                hits_ground: data.aoe_to_ground,
                roll,
                max_targets: 0,
            }));
        }
        let Some(area) = &card.area_effect else { return Ok(None) };
        let data = read(self.records.area_effect(area))?;
        let speed = data.hit_speed_ms;
        let hits = i64::from(if speed > 0 { data.life_duration_ms.div_euclid(speed) } else { 1 }.max(1));
        let mut max_targets = 0;
        let (damage, tower) = if let Some(projectile) = &data.projectile {
            let (_, damage, tower) = self.projectile(projectile)?;
            if data.maximum_targets > 0 {
                max_targets = i64::from(data.maximum_targets) * hits;
            }
            (damage, tower)
        } else if let Some(typed) = &data.typed_damage {
            let amount = |crown| i64::from(self.scaled(typed.amount(crown, crown), &data.rarity, ScalingMode::CardDamage)) * hits;
            (amount(false), amount(true))
        } else {
            let damage = i64::from(self.scaled(data.damage, &data.rarity, ScalingMode::CardDamage)) * hits;
            let tower = direct_hit::crown_tower_damage(data.crown_tower_damage_percent, damage as i32);
            (damage, i64::from(tower))
        };
        Ok(Some(SpellFacts {
            radius: if radius != 0 { radius } else { i64::from(data.radius) },
            damage,
            tower_damage: tower,
            hits_air: true,
            hits_ground: true,
            roll: 0,
            max_targets,
        }))
    }
}

fn reader(shared: &Shared, level: i32) -> Reader {
    Reader { records: BattleRecords::new(shared.tables.clone()), level, globals: ScalingGlobals::standard() }
}

/// `VectorBattle.spell_facts(level)`: by vocabulary id, in the spell table's row order.
pub fn spell_facts(shared: &Shared, level: i32) -> Result<Vec<(i32, SpellFacts)>, String> {
    fault::quiet_panics();
    let reader = reader(shared, level);
    let mut facts = Vec::new();
    let table = shared.tables.table(CARD_TABLES[2].0).map_err(|e| format!("{e:?}"))?;
    for row in table.rows() {
        let name = row.name();
        if !row.bool("OnlyEnemies").map_err(|e| format!("{name}: {e:?}"))? {
            continue;
        }
        if let Ok(Ok(Some(fact))) = fault::caught(|| reader.spell(name))
            && fact.radius > 0
        {
            facts.push((shared.vocabulary.id(name), fact));
        }
    }
    Ok(facts)
}

/// `VectorBattle.unit_facts(level)`: by vocabulary id, troop cards' rows then building cards'.
pub fn unit_facts(shared: &Shared, level: i32) -> Result<Vec<(i32, UnitFacts)>, String> {
    fault::quiet_panics();
    let reader = reader(shared, level);
    let mut facts = Vec::new();
    for (table, _) in &CARD_TABLES[..2] {
        for row in shared.tables.table(table).map_err(|e| format!("{e:?}"))?.rows() {
            let name = row.name();
            let Ok(Ok(card)) = fault::caught(|| read(reader.records.card(name))) else { continue };
            let Some(unit) = &card.unit else { continue };
            let Some(id) = shared.vocabulary.try_id(&unit.name) else { continue };
            // Outside the card's refusal: a level the scaling refuses fails the call.
            let hitpoints = fault::caught(|| reader.scaled(unit.hitpoints, &unit.rarity, ScalingMode::CardHitpoints))
                .map_err(|p| format!("{name}: {}", fault::panic_message(&*p)))?;
            let fact = UnitFacts {
                unit: id,
                range: unit.range,
                buildings_only: unit.target_only_buildings,
                building: unit.building,
                hitpoints,
            };
            facts.push((shared.vocabulary.id(name), fact));
        }
    }
    Ok(facts)
}
