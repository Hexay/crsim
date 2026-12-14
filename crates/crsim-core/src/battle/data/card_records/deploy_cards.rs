//! CardRecords' deploy card: a troop, building or spell card's placement, which card rows are
//! spells and which unit + cast mixes are refused.

use std::sync::Arc;

use crsim_tables::battle::data::game_row::GameRow;

use super::{CardRecords, augmented_card, card_row};
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::client_17_456;
use crate::battle::data::failure::{Built, Failure, check_argument};
use crate::battle::data::row_reader::{PROJECTILES, set};
use crate::battle::deploy::deploy_card::{DeployCard, DeployCardListed};
use crate::battle::unit::unit_data::UnitData;

/// The columns of a spell card the cast does not model yet; a spell that sets one is refused.
const UNMODELLED_SPELL_COLUMNS: [&str; 3] = [
    "Mirror",
    "CustomClassType",
    "UseProjectedTimeSummon",
];

fn some_if(present: bool, row: &GameRow, column: &str) -> Built<Option<String>> {
    Ok(if present { Some(row.string(column)?) } else { None })
}

impl CardRecords {
    /// A troop or building card's placement as the battle reads it, or a spell's for a card that
    /// names no unit but casts.
    pub fn card(&self, records: &BattleRecords, name: &str) -> Built<DeployCard> {
        let row = card_row(records.tables(), name)?;
        let names_unit = set(row, "SummonCharacter")
            || set(row, "SummonCharacterSecond")
            || set(row, "SummonCharactersList");
        let casts = set(row, "Projectile") || set(row, "AreaEffectObject");
        if !names_unit && casts {
            return self.spell(records, row);
        }
        let area_effect = set(row, "AreaEffectObject");
        // A recorded battle: SkeletonArmy3 (no SpellAsDeploy) places its units, then casts its area effect, on one tick.
        if area_effect && set(row, "Projectile") {
            return Err(Failure::unsupported(format!(
                "{name} makes an area effect as well as a unit, with a projectile besides, which the cast \
                 does not model"
            )));
        }
        if casts && !area_effect && row.bool("SpellAsDeploy")? {
            return Err(Failure::unsupported(format!(
                "{name} deploys as a spell with a unit and a projectile, which moves the \
                 projectile's start and is not modelled"
            )));
        }
        let listed = self.listed(records, row)?;
        let names_character = !row.string("SummonCharacter")?.is_empty();
        if !listed.is_empty() && !names_character && set(row, "SummonCharacterSecond") {
            return Err(Failure::unsupported(format!(
                "{name} lists its characters besides a second group but no first, which no card \
                 does, not modelled"
            )));
        }
        check_argument(!listed.is_empty() || names_character, || {
            format!("{name} summons no character")
        })?;
        let second = row.string("SummonCharacterSecond")?;
        let summoned = if names_character {
            records.unit(&row.string("SummonCharacter")?)?
        } else {
            listed[0].unit.clone()
        };
        Ok(DeployCard {
            name: row.name().to_owned(),
            unit: Some(summoned.clone()),
            count: row.int_value("SummonNumber")?.max(1),
            secondary: if second.is_empty() { None } else { Some(records.unit(&second)?) },
            secondary_count: row.int_value("SummonCharacterSecondCount")?,
            summon_radius: row.int_value("SummonRadius")?,
            summon_width: row.int_value("SummonWidth")?,
            summon_deploy_delay_ms: row.int_value("SummonDeployDelay")?,
            summon_deploy_delay_second_ms: row.int_value("SummonDeployDelaySecond")?,
            can_deploy_on_enemy_side: row.bool("CanDeployOnEnemySide")?,
            can_place_on_buildings: row.bool("CanPlaceOnBuildings")?,
            can_place_on_water: row.bool("CanPlaceOnWater")?,
            full_lane_deploy: row.bool("FullLaneDeploy")?,
            touchdown_limited_deploy: row.bool("TouchdownLimitedDeploy")?,
            deploy_w_tile_margin: row.int_value("DeployWTileMargin")?,
            deploy_start_y: row.int_value("DeployStartY")?,
            deploy_end_y: row.int_value("DeployEndY")?,
            projectile: some_if(set(row, "Projectile"), row, "Projectile")?,
            area_effect: some_if(area_effect, row, "AreaEffectObject")?,
            // A unit that tunnels and morphs as it surfaces is searched for as its morph.
            search_unit: tunnel_morph(records, &summoned)?,
            spell_as_deploy: area_effect,
            radius: row.int_value("Radius")?,
            multiple_projectiles: row.int_value("MultipleProjectiles")?,
            projectile_waves: row.int_value("ProjectileWaves")?,
            projectile_wave_interval_ms: row.int_value("ProjectileWaveInterval")?,
            projectile_interval_ms: row.int_value("ProjectileInterval")?,
            listed,
            list_offsets_x_mirrored: row.bool("CharactersOffsetsXMirrored")?,
            list_mirror_by_half_only: client_17_456::plays(records.tables().version()),
            custom_first_projectile: None,
            base_card: None,
            group: row.bool("IsAGroup")?,
            on_execute_action: None,
            names_character,
        })
    }

    /// The characters a card lists, each with its offsets and its delay (the delay list's entry at
    /// its index, else the list's last); a list longer than either offset list is refused.
    fn listed(&self, records: &BattleRecords, row: &GameRow) -> Built<Vec<DeployCardListed>> {
        let names = row.strings("SummonCharactersList")?;
        let xs = row.ints("SummonCharactersOffsetsX")?;
        let ys = row.ints("SummonCharactersOffsetsY")?;
        if xs.len() < names.len() || ys.len() < names.len() {
            return Err(Failure::unsupported(format!(
                "{} lists more characters than offsets, which the placement reads past",
                row.name()
            )));
        }
        let delays = row.ints("SummonCharactersDelayList")?;
        let mut listed = Vec::new();
        for (j, name) in names.iter().enumerate() {
            let delay = if delays.is_empty() { 0 } else { delays[j.min(delays.len() - 1)] };
            listed.push(DeployCardListed {
                unit: records.unit(name)?,
                offset_x: xs[j],
                offset_y: ys[j],
                delay_ms: delay,
            });
        }
        Ok(listed)
    }

    /// A spell card: no unit, the projectile it casts or the area effect it creates, and the unit
    /// its placement is searched for (its projectile's spawned character, or that one's morph).
    fn spell(&self, records: &BattleRecords, row: &GameRow) -> Built<DeployCard> {
        for column in UNMODELLED_SPELL_COLUMNS {
            if set(row, column) {
                return Err(Failure::unsupported(format!(
                    "{} sets {column}, which the spell's cast does not model",
                    row.name()
                )));
            }
        }
        let projectile = some_if(set(row, "Projectile"), row, "Projectile")?;
        let area_effect = some_if(set(row, "AreaEffectObject"), row, "AreaEffectObject")?;
        let mut search_unit = None;
        if let Some(projectile) = &projectile {
            let projectile_row = records.tables().table(PROJECTILES)?.row(projectile)?;
            if set(projectile_row, "SpawnCharacter") {
                let spawned = records.unit(&projectile_row.string("SpawnCharacter")?)?;
                search_unit = Some(tunnel_morph(records, &spawned)?.unwrap_or(spawned));
            }
        }
        Ok(DeployCard {
            name: row.name().to_owned(),
            unit: None,
            count: 0,
            secondary: None,
            secondary_count: 0,
            summon_radius: 0,
            summon_width: 0,
            summon_deploy_delay_ms: 0,
            summon_deploy_delay_second_ms: 0,
            can_deploy_on_enemy_side: row.bool("CanDeployOnEnemySide")?,
            can_place_on_buildings: row.bool("CanPlaceOnBuildings")?,
            can_place_on_water: row.bool("CanPlaceOnWater")?,
            full_lane_deploy: row.bool("FullLaneDeploy")?,
            touchdown_limited_deploy: row.bool("TouchdownLimitedDeploy")?,
            deploy_w_tile_margin: row.int_value("DeployWTileMargin")?,
            deploy_start_y: row.int_value("DeployStartY")?,
            deploy_end_y: row.int_value("DeployEndY")?,
            projectile,
            area_effect,
            search_unit,
            spell_as_deploy: row.bool("SpellAsDeploy")?,
            radius: row.int_value("Radius")?,
            multiple_projectiles: row.int_value("MultipleProjectiles")?,
            projectile_waves: row.int_value("ProjectileWaves")?,
            projectile_wave_interval_ms: row.int_value("ProjectileWaveInterval")?,
            projectile_interval_ms: row.int_value("ProjectileInterval")?,
            listed: Vec::new(),
            list_offsets_x_mirrored: false,
            list_mirror_by_half_only: false,
            custom_first_projectile: some_if(
                set(row, "CustomFirstProjectile"),
                row,
                "CustomFirstProjectile",
            )?,
            base_card: augmented_card(records.tables(), row.name())?,
            group: false,
            on_execute_action: some_if(set(row, "OnExecuteAction"), row, "OnExecuteAction")?,
            names_character: false,
        })
    }
}

/// The row a unit that tunnels morphs into as it surfaces, or None for none.
fn tunnel_morph(records: &BattleRecords, unit: &UnitData) -> Built<Option<Arc<UnitData>>> {
    match &unit.spawn_pathfind_morph {
        None => Ok(None),
        Some(morph) => Ok(Some(records.unit(morph)?)),
    }
}
