//! A unit's ability row and champion flag, and the action its OnStartingAction names.

use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_table::GameTable;
use crsim_tables::battle::data::game_tables::GameTables;

use super::CHARACTER_ABILITIES;
use super::columns::{
    INERT_ABILITY_COLUMNS, PENDING_ABILITY_COLUMNS, PRESENTATION_ABILITY_COLUMNS,
    UNMODELLED_ABILITY_COLUMNS,
};
use super::unmodelled::unmodelled_tag;
use crate::battle::data::failure::{Built, check_argument};
use crate::battle::data::row_reader::{
    action_name, inline_action_name, names_only, set, tag_bits, with_unread,
};
use crate::battle::unit::ability_data::AbilityData;

fn ability_row<'a>(tables: &'a GameTables, row: &GameRow, ability: &str) -> Built<&'a GameRow> {
    let abilities: &GameTable = tables.table(CHARACTER_ABILITIES)?;
    check_argument(abilities.has(ability), || {
        format!(
            "{} names the ability {ability}, which the game tables lack",
            row.name()
        )
    })?;
    Ok(abilities.row(ability)?)
}

/// Whether a unit is a champion: its ability row says so, or says nothing. None without one.
pub(super) fn champion(tables: &GameTables, row: &GameRow) -> Built<bool> {
    let ability = row.string("Ability")?;
    if ability.is_empty() {
        return Ok(false);
    }
    let ability_row = ability_row(tables, row, &ability)?;
    Ok(!ability_row.has("IsChampion") || ability_row.bool("IsChampion")?)
}

fn named(row: &GameRow, column: &str) -> Built<Option<String>> {
    Ok(if set(row, column) {
        Some(row.string(column)?)
    } else {
        None
    })
}

/// A unit's ability row, or None for a unit without one. An inline activation action is the
/// actions table's row named after the ability and the column.
pub(super) fn ability(tables: &GameTables, row: &GameRow) -> Built<Option<AbilityData>> {
    let name = row.string("Ability")?;
    if name.is_empty() {
        return Ok(None);
    }
    let ability = ability_row(tables, row, &name)?.tracking();
    let mut data = AbilityData {
        name: name.clone(),
        cast_time_ms: ability.int_value("CastTime")?,
        trigger_delay_ms: ability.int_value("TriggerDelay")?,
        keep_current_target: ability.bool("KeepCurrentTarget")?,
        champion: !ability.has("IsChampion") || ability.bool("IsChampion")?,
        on_activation_action: inline_action_name(tables, &ability, "OnActivationAction")?,
        buff: named(&ability, "Buff")?,
        buff_time_ms: ability.int_value("BuffTime")?,
        mana_cost: ability.int_value("ManaCost")?,
        // A RefundWindow that is not positive takes the trigger delay, as the game's loader does.
        refund_window_ms: if ability.int_value("RefundWindow")? > 0 {
            ability.int_value("RefundWindow")?
        } else {
            ability.int_value("TriggerDelay")?
        },
        refund_until_delivered: ability.bool("RefundUntilDelivered")?,
        refund_until_group_delivered: ability.bool("RefundUntilGroupDelivered")?,
        cooldown_ms: ability.int_value("Cooldown")?,
        max_charges: ability.int_value("MaxCharges")?,
        dash_range: ability.int_value("DashRange")?,
        pending_buff: named(&ability, "PendingBuff")?,
        switch_lanes: ability.bool("SwitchLanes")?,
        activation_spawn_character: named(&ability, "ActivationSpawnCharacter")?,
        area_effect_object: named(&ability, "AreaEffectObject")?,
        ability_state_duration_ms: ability.int_value("AbilityStateDuration")?,
        game_tags_while_ability_active: tag_bits(
            tables,
            &ability.string("GameTagsWhileAbilityActive")?,
        )?,
        resurrect_base_count: ability.int_value("ResurrectBaseCount")?,
        resurrect_enemies: ability.bool("ResurrectEnemies")?,
        resurrect_own_troops: ability.bool("ResurrectOwnTroops")?,
        spawn_limit: ability.int_value("SpawnLimit")?,
        souls_from_deaths: !ability.has("ResurrectChargesExpression"),
        resurrect_charges_expression: named(&ability, "ResurrectChargesExpression")?,
        spawn_count_reset_action: inline_action_name(tables, &ability, "SpawnCountResetAction")?,
        cast_orientation: named(&ability, "CastOrientationAngleExpression")?,
        unmodelled_columns: unmodelled_ability_columns(&ability)?,
    };
    data.unmodelled_columns = with_unread(
        data.unmodelled_columns,
        &ability,
        PRESENTATION_ABILITY_COLUMNS,
        INERT_ABILITY_COLUMNS,
        PENDING_ABILITY_COLUMNS,
    );
    Ok(Some(data))
}

/// The ability columns the battle does not model, and GameTagsWhileAbilityActive when it names
/// a tag whose reader is not modelled.
fn unmodelled_ability_columns(ability: &GameRow) -> Built<Vec<String>> {
    let mut columns = Vec::new();
    for column in UNMODELLED_ABILITY_COLUMNS {
        if set(ability, column) {
            columns.push((*column).to_owned());
        }
    }
    if unmodelled_tag(&ability.string("GameTagsWhileAbilityActive")?) {
        columns.push("GameTagsWhileAbilityActive".to_owned());
    }
    Ok(columns)
}

/// The action row a unit's OnStartingAction names; None for none. An inline bare ActionBerserk,
/// ActionBurstAttack, area-effect-only ActionSpawn or group of named rows is the actions table's
/// row named after the unit and the column; any other inline row is refused before 17.456.
pub(super) fn starting_action_name(tables: &GameTables, row: &GameRow) -> Built<Option<String>> {
    let value = row.value("OnStartingAction");
    let object = value.filter(|v| v.is_object());
    let class = |v: crsim_tables::JNode<'_>| v.path("ClassType").as_text();
    let berserk = object.is_some_and(|v| v.size() == 1 && class(v) == "ActionBerserk");
    let area_effect = object.is_some_and(|v| {
        v.size() == 3
            && class(v) == "ActionSpawn"
            && v.path("SpawnType").as_text() == "AreaEffectType"
            && v.path("SpawnData").is_textual()
    });
    let burst_attack = object.is_some_and(|v| class(v) == "ActionBurstAttack");
    let named_group =
        object.is_some_and(|v| class(v) == "ActionGroup" && names_only(v.path("SubActions")));
    // 17.456 exports every inline row (BarbLogProjectile_crazy1's projectile spawn, craft MEB).
    let exported = crate::battle::data::client_17_456::plays(tables.version());
    if exported || berserk || burst_attack || area_effect || named_group {
        inline_action_name(tables, row, "OnStartingAction")
    } else {
        action_name(row, "OnStartingAction")
    }
}
