//! The 17.456 buffs the pending-damage rule counts as healing through the per-hit Heal column
//! (`BattleValidatorQueries::pending_damage_buff_holds`). Natively checked: BattleHealerAll (RT1/RT5,
//! offA-17), HealSpiritBuff (RT6, offC heal1), BatsEV1_Heal (offA-12/22). Tables: `CRSIM_TABLES_17456`
//! or ~/.crsim/tables/17.456.261204; skipped without them.

mod common;

use crsim_core::battle::data::buff_records::BuffRecords;
use crsim_core::battle::data::game_versions;

const REACHED: &[&str] = &[
    "BatsEV1_Heal", "BattleHealerAll", "BattleHealerAll_2026", "BattleHealerSelf", "BattleHealerSpawnBuff",
    "BattleHealerSpawnBuff_2026", "Berserker_crazy_1_Heal", "Berserker_crazy_L_Heal", "Heal", "HealModeHeal",
    "HealSpiritBuff", "MysteryBuff_Heal", "PekkaEV1_HealMax", "PekkaEV1_HealMed", "PekkaEV1_HealMin", "RegenT",
    "SuperMiniPekkaPancakesHeal", "WarmUp", "Witch_EV1_Heal_Buff",
];

#[test]
fn per_hit_heal_buffs_are_pinned() {
    let Some(tables) = common::tables(Some("CRSIM_TABLES_17456"), game_versions::DATA_17_456_261204) else {
        return;
    };
    let records = BuffRecords::new();
    let mut reached: Vec<String> = tables
        .table("character_buffs")
        .expect("character_buffs")
        .rows()
        .filter_map(|row| records.buff(&tables, row.name()).ok().map(|b| (row.name().to_owned(), b)))
        .filter(|(_, b)| b.per_hit.as_ref().is_some_and(|p| p.heal >= 1))
        .map(|(name, _)| name)
        .collect();
    reached.sort();
    assert_eq!(reached, REACHED, "per-hit heal buffs");
}
