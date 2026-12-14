//! The game tables of client 17.456, loaded beside 16.635.8 with every change that
//! needs native evidence refused by name. Nothing here runs for a 16.635 data version.

#[cfg(test)]
mod tests;

use crsim_tables::battle::data::game_tables::GameTables;

use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::failure::{Built, Failure};
use crate::battle::data::game_versions;

/// Cards first shipped in 17.456: behaviour no reference battle has shown yet.
pub const NEW_CARDS: [&str; 0] = [];

/// The characters of `NEW_CARDS`.
pub const NEW_UNITS: [&str; 0] = [];

/// Cards 17.456 added whose natives are all on the 1v1 and 2v2 arenas.
pub const STANDARD_ARENA_NATIVES_ONLY: [&str; 2] = ["BarbarianKing", "ArcherQueen_EV1"];

/// The refusal for a play of `card` on a map no native of it shows, if it is one.
pub fn map_refusal(card: &str, standard_1v1: bool, team_2v2: bool) -> Option<String> {
    if standard_1v1 || team_2v2 || !STANDARD_ARENA_NATIVES_ONLY.contains(&card) {
        return None;
    }
    Some(format!("{card} on a map other than the 1v1 and 2v2 arenas: no native"))
}

/// The buff columns 17.456 adds that no native battle defines yet (Damage and Heal are modelled:
/// buff_records/per_hit.rs; ScaleExpression is presentation: buff_records.rs).
pub const NEW_BUFF_COLUMNS: [&str; 1] = ["ContinuousEffectScale"];

/// Whether the tables are of a 17.456 data version.
pub fn plays(version: &str) -> bool {
    game_versions::CLIENT_17_456_261206_DATA.contains(&version)
}

fn refused(tables: &GameTables, what: String) -> Failure {
    Failure::unsupported(format!(
        "data version {}: {what}, not modelled until native 17.456 battles define it",
        tables.version()
    ))
}

/// A card new in 17.456 refuses; any other card is the tables' as read.
pub fn check_card(tables: &GameTables, name: &str) -> Built<()> {
    if NEW_CARDS.contains(&name) {
        return Err(refused(tables, format!("{name} is a card new in client 17.456")));
    }
    Ok(())
}

/// A unit of a new card refuses.
pub fn check_unit(tables: &GameTables, name: &str) -> Built<()> {
    if NEW_UNITS.contains(&name) {
        return Err(refused(tables, format!("{name} is a unit of a card new in client 17.456")));
    }
    Ok(())
}

/// A buff that sets a 17.456 per-hit Damage/Heal descriptor or a scale expression refuses.
pub fn check_buff(tables: &GameTables, name: &str) -> Built<()> {
    let table = tables.table("character_buffs")?;
    let row = if table.has(name) { Some(table.row(name)?) } else { tables.inline_buff(name) };
    let Some(row) = row else { return Ok(()) };
    let set: Vec<&str> =
        NEW_BUFF_COLUMNS.iter().copied().filter(|c| row.value(c).is_some()).collect();
    if set.is_empty() {
        return Ok(());
    }
    Err(refused(
        tables,
        format!("the buff {name} sets the 17.456 buff column(s) [{}]", set.join(", ")),
    ))
}

/// A behaviour flag 17.456 no longer publishes (the client hardcodes it): None, for the caller to
/// default. Any other version reads it as a published global, absent or not.
pub fn published_flag(records: &BattleRecords, name: &str) -> Built<Option<bool>> {
    if plays(records.tables().version()) && !records.tables().table("globals")?.has(name) {
        return Ok(None);
    }
    records.global_boolean(name).map(Some)
}
