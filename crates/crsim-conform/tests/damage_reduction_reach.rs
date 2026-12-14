//! The 17.456 buffs whose DamageReduction now applies once (at entry) to area-effect damage, damage-buff
//! ticks and damage-taking actions' hits (`buff_component::unprotected_reduction`). Natively checked:
//! Knight_Fortify_EV1 (offC heal2, Vines stem, ZP, walk fede98), ValkyrieHero_Damage_Reduction_Buff (596714,
//! VKa, MiniTornado stem, walk 60ca68/df2243), ShieldBoostMonk (walk a32f28's deflect hits).
//! Tables: `CRSIM_TABLES_17456` or ~/.crsim/tables/17.456.261204; skipped without them.

mod common;

use crsim_core::battle::data::buff_records::BuffRecords;
use crsim_core::battle::data::game_versions;

const REACHED: &[&str] = &[
    "DarkElixirBuff", "Golem_crazy_1_shield_buff", "Knight_Fortify_EV1", "ShieldBoostMonk",
    "SuperKnight_ShieldBuff_other", "ValkyrieHero_Damage_Reduction_Buff", "ronin_crazy_2_shield_buff",
    "ronin_crazy_L_shield_buff",
];

#[test]
fn damage_reduction_buffs_are_pinned() {
    let Some(tables) = common::tables(Some("CRSIM_TABLES_17456"), game_versions::DATA_17_456_261204) else {
        return;
    };
    let records = BuffRecords::new();
    let mut reached: Vec<String> = tables
        .table("character_buffs")
        .expect("character_buffs")
        .rows()
        .filter_map(|row| records.buff(&tables, row.name()).ok().map(|b| (row.name().to_owned(), b)))
        .filter(|(_, b)| b.damage_reduction != 0)
        .map(|(name, _)| name)
        .collect();
    reached.sort();
    assert_eq!(reached, REACHED, "DamageReduction buffs");
}
