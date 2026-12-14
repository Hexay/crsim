// Native-derived.
//! A row's ReplaceSpawnGroups: its one group's objects stand in each side's towers (libg 0x1001814), at the
//! side's tower levels. Only Heist's is admitted (`mode_gate::verified_heist`).

use crsim_tables::battle::data::game_row::GameRow;

use super::ReplayScenario;
use super::constants::GAME_MODES;
use crate::battle::replay::scenario_error::Scenario;
use crate::battle::unit::standard1v1_battle::Towers;

pub const REPLACE_SPAWN_GROUPS: &str = "ReplaceSpawnGroups";

/// The one spawn group a row puts in place of every side's towers, if it replaces them.
pub fn replaced_spawn_group(mode: &GameRow) -> Scenario<Option<String>> {
    let groups = mode.strings(REPLACE_SPAWN_GROUPS)?;
    Ok(match groups.as_slice() {
        [group] => Some(group.clone()),
        _ => None,
    })
}

impl ReplayScenario {
    /// The sides' `towers` as the played mode places them: its replacement spawn group, else each side's own.
    pub(super) fn mode_towers(&self, towers: Vec<Towers>) -> Scenario<Vec<Towers>> {
        let mode = self.tables.table(GAME_MODES)?.row(&self.played_mode)?;
        Ok(match replaced_spawn_group(mode)? {
            Some(spawn_group) => towers.into_iter().map(|side| Towers { spawn_group: spawn_group.clone(), ..side }).collect(),
            None => towers,
        })
    }
}
