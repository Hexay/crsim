//! Client 17.456's per-hit buff descriptors, `Damage {BaseDamage, BuildingDamage,
//! TowerDamage, Effect, Flags}` and `Heal {BaseHealing, MaxHealPercent, TowerHealing}`, which replace
//! DamagePerSecond, CrownTowerDamagePercent/PerHit, HealPerSecond and AllowedOverHealPerc. A row of
//! 16.635 has neither.

use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::{GameRow, is_whole};

use crate::battle::data::failure::{Built, Failure};
use crate::battle::unit::buff_data::PerHit;

const DAMAGE_KEYS: [&str; 5] = ["BaseDamage", "BuildingDamage", "TowerDamage", "Effect", "Flags"];
const HEAL_KEYS: [&str; 3] = ["BaseHealing", "MaxHealPercent", "TowerHealing"];
const DAMAGE_FLAGS: [&str; 1] = ["DamagesHidden"];

/// The row's per-hit amounts and its 17.456 heal cap (`MaxHealPercent`), None for a 16.635 row.
/// A descriptor key or damage flag not modelled refuses by name.
pub fn per_hit(row: &GameRow) -> Built<Option<(PerHit, i32)>> {
    let damage = row.value("Damage").filter(|v| !v.is_null());
    let heal = row.value("Heal").filter(|v| !v.is_null());
    if damage.is_none() && heal.is_none() {
        return Ok(None);
    }
    for (column, node, keys) in [("Damage", damage, &DAMAGE_KEYS[..]), ("Heal", heal, &HEAL_KEYS[..])] {
        if let Some(node) = node
            && let Some(key) = node.field_names().find(|k| !keys.contains(k))
        {
            return Err(Failure::unsupported(format!(
                "data version 17.456: the buff {} sets {column}.{key}, not modelled until native 17.456 \
                 battles define it",
                row.name()
            )));
        }
    }
    let int = |node: Option<JNode<'_>>, key: &str| -> Built<Option<i32>> {
        match node.and_then(|n| n.get(key)).filter(|v| !v.is_null()) {
            None => Ok(None),
            Some(v) if is_whole(v) => Ok(Some(v.as_int())),
            Some(_) => Err(Failure::unsupported(format!("the buff {} has a non-integer {key}", row.name()))),
        }
    };
    let mut damages_hidden = false;
    for flag in damage.and_then(|n| n.get("Flags")).filter(|v| !v.is_null()).into_iter().flat_map(|v| v.elements()) {
        let name = flag.text_value().unwrap_or("(not text)");
        if !DAMAGE_FLAGS.contains(&name) {
            return Err(Failure::unsupported(format!(
                "data version 17.456: the buff {} sets the damage flag {name}, not modelled",
                row.name()
            )));
        }
        damages_hidden = true;
    }
    let per_hit = PerHit {
        damage: int(damage, "BaseDamage")?.unwrap_or(0),
        building_damage: int(damage, "BuildingDamage")?,
        tower_damage: int(damage, "TowerDamage")?.unwrap_or(0),
        heal: int(heal, "BaseHealing")?.unwrap_or(0),
        tower_healing: int(heal, "TowerHealing")?,
        damages_hidden,
    };
    Ok(Some((per_hit, int(heal, "MaxHealPercent")?.unwrap_or(0))))
}
