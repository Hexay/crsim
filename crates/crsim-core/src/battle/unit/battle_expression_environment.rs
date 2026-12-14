//! The environment an entity's expressions compile and evaluate against. Evaluation draws from the
//! random and reads entities, so `BattleExpressionEnvironment` holds `&mut BattleWorld` for one
//! evaluation; `BattleExpressionResolver` holds `&BattleWorld` for compiling only.
//! Split: battle_expression_environment/call.rs holds `call`, answers.rs the
//! private answers it calls.

mod answers;
mod call;

use crsim_tables::Refusal;

use crate::battle::action::action_context;
use crate::battle::data::client_17_456;
use crate::battle::data::failure::Failure;
use crate::battle::expression::battle_functions::{self, ALL};
use crate::battle::expression::expression_environment::{ExpressionEnvironment, Function};
use crate::pathfinding::grid_entities::EntityRef;

use super::battle_world::BattleWorld;

/// `BattleFunctions.id(name)` at compile time; a name outside the table fails the build.
const fn id(name: &str) -> i32 {
    let mut i = 0;
    while i < ALL.len() {
        let a = ALL[i].name.as_bytes();
        let b = name.as_bytes();
        if a.len() == b.len() {
            let mut j = 0;
            while j < a.len() && a[j] == b[j] {
                j += 1;
            }
            if j == a.len() {
                return ALL[i].id;
            }
        }
        i += 1;
    }
    panic!("no battle function of that name")
}

pub const KING_TOWER_DAMAGED: i32 = id("king_tower_damaged");
pub const COOP_KING_TOWER_DAMAGED: i32 = id("coop_king_tower_damaged");
pub const TOWER_DESTROYED: i32 = id("tower_destroyed");
pub const COOP_TOWER_DESTROYED: i32 = id("coop_tower_destroyed");
pub const IS_NPC_BATTLE: i32 = id("is_npc_battle");
pub const X: i32 = id("x");
pub const Y: i32 = id("y");
pub const TEAM_INDEX: i32 = id("team_index");
pub const TEAM_Y_DIRECTION: i32 = id("team_y_direction");
pub const MAP_WIDTH: i32 = id("map_width");
pub const MAP_HEIGHT: i32 = id("map_height");
pub const HAS_DATA: i32 = id("has_data");
pub const RAND: i32 = id("rand");
pub const GET_RADIUS: i32 = id("get_radius");
pub const TARGET_IN_RANGE: i32 = id("target_in_range");
pub const TARGET_IS_GROUND: i32 = id("target_is_ground");
pub const ATTACK_COUNT: i32 = id("attack_count");
pub const HIT_TIMER: i32 = id("hit_timer");
pub const IS_CLONE: i32 = id("is_clone");
pub const IS_MOVING: i32 = id("is_moving");
pub const IS_KAMIKAZING: i32 = id("is_kamikazing");
pub const IS_ACTIVE_OR_SECONDARY_CHAMPION: i32 = id("is_active_or_secondary_champion");
pub const IS_CHAMPION: i32 = id("is_champion");
pub const IS_DEPLOYING: i32 = id("is_deploying");
pub const IS_COMBAT_ENABLED: i32 = id("is_combat_enabled");
pub const ABILITY_CHARGES_LEFT: i32 = id("ability_charges_left");
pub const IS_VALID_POSITION: i32 = id("is_valid_position");
pub const IS_DODGING_DAMAGE: i32 = id("is_dodging_damage");
pub const HAS_CROWN_TOWER_IN_RANGE: i32 = id("has_crown_tower_in_range");
pub const IS_CROWN_TOWER: i32 = id("is_crown_tower");
pub const IS_BUILDING: i32 = id("is_building");
pub const GROUP_COUNT: i32 = id("group_count");
pub const CHARACTER_LEVEL: i32 = id("character_level");
pub const TARGET_HP: i32 = id("target_hp");
pub const IS_ENOUGH_TO_KILL_TARGET: i32 = id("is_enough_to_kill_target");
pub const DAMAGE: i32 = id("damage");
pub const SCALE: i32 = id("scale");
pub const DIRECTION_OFFSET_X: i32 = id("direction_offset_x");
pub const DIRECTION_OFFSET_Y: i32 = id("direction_offset_y");
pub const LEVEL_STEPS_MASK: i32 = 0xff;
pub const NO_CHARGES: i32 = -1;
pub const HP: i32 = id("hp");
pub const MAX_HP: i32 = id("max_hp");
pub const TARGET_MAX_HP: i32 = id("target_max_hp");
pub const HIT_POINTS_SLOT: i32 = 2;
pub const GROWTH_PERCENT: i32 = 100;
pub const NEUTRAL_SIDE: i32 = 100;
pub const NEUTRAL_TEAM: i32 = 2;
pub const DATA_CALL_BASE: i32 = 100_000;
pub const DATA_ROW_BASE: i32 = 30_000;
pub const VARIABLE_BASE: i32 = 20_000;
pub const GAME_TAG_BASE: i32 = 10_000;
pub const AS_INT_NAME: &str = "as_int";
pub const SELF_NAME: &str = "self";
pub const SELF: i32 = 9_001;
pub const LIST_CONTAINS_NAME: &str = "list_contains";
pub const LIST_CONTAINS: i32 = 9_002;
pub const AS_INT: i32 = 9_000;
pub const AS_INT_NO_DEFAULT: i32 = -1;
pub const PRINCESS_TOWERS_KEPT: i32 = 2;

/// The environment for one evaluation: `context` is the WorldEntity the expression reads.
pub struct BattleExpressionEnvironment<'a> {
    pub context: EntityRef,
    pub world: &'a mut BattleWorld,
}

/// The same environment for compiling: it resolves names and never calls.
pub struct BattleExpressionResolver<'a> {
    pub context: EntityRef,
    pub world: &'a BattleWorld,
}

/// A record failure inside a step: a refusal stays one, anything else a plain panic.
fn rethrown(failure: Failure) -> ! {
    match failure {
        Failure::Unsupported(refusal) => std::panic::panic_any(refusal),
        other => panic!("{other}"),
    }
}

/// Gotcha: compiling holds `&BattleWorld`, so `dataRow` can't register a named row in the world's
/// list for the call id to carry its place; a data row's call id carries its answer (the global
/// id, 0 for a negative call id) instead. What an expression evaluates to is the same.
/// The variable and tag lookups read `variable_keys`/`game_tag_index` (plain lookups).
pub fn resolve(w: &BattleWorld, name: &str) -> Option<Function> {
    if name.eq_ignore_ascii_case(AS_INT_NAME) {
        return Some(Function::new(AS_INT, 1, 2));
    }
    if let Some(entry) = battle_functions::by_name(name) {
        return Some(Function::new(entry.id, entry.min_arguments, entry.max_arguments));
    }
    if name == SELF_NAME {
        return Some(Function::new(SELF, 0, 0));
    }
    // libg 0x129b968 case 0x36; 16.635 leaves it an unknown symbol.
    if name.eq_ignore_ascii_case(LIST_CONTAINS_NAME)
        && w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()))
    {
        return Some(Function::new(LIST_CONTAINS, 2, 2));
    }
    if let Some(&key) = w.variable_keys.get(name) {
        return Some(Function::new(VARIABLE_BASE + key, 0, 0));
    }
    if let Some(&tag) = w.game_tag_index.get(name) {
        return Some(Function::new(GAME_TAG_BASE + tag, 0, 0));
    }
    let global_id = data_row_global_id(w, name)?;
    let call_id = DATA_CALL_BASE.wrapping_add(global_id);
    if (0..DATA_CALL_BASE).contains(&call_id) {
        std::panic::panic_any(Refusal::new(format!(
            "the data row {name} has a global id whose call id falls among the other calls; what \
             it answers is not established"
        )));
    }
    let answer = if call_id < 0 { 0 } else { call_id - DATA_CALL_BASE };
    Some(Function::new(DATA_ROW_BASE + answer, 0, 0))
}

/// `world.dataRowId(world.dataRow(name))` without the registration (see `resolve`).
fn data_row_global_id(w: &BattleWorld, name: &str) -> Option<i32> {
    if let Some(&index) = w.data_row_index.get(name) {
        return Some(w.data_row_ids[index as usize]);
    }
    let records = w.records.as_ref()?;
    records.unit_global_id(name).unwrap_or_else(|f| rethrown(f))
}

pub fn constant(name: &str) -> Option<i32> {
    name.strip_prefix('#').map(action_context::key)
}

impl ExpressionEnvironment for BattleExpressionEnvironment<'_> {
    fn resolve(&self, name: &str) -> Option<Function> {
        resolve(self.world, name)
    }

    fn constant(&self, name: &str) -> Option<i32> {
        constant(name)
    }

    fn call(&mut self, id: i32, arguments: &[i32]) -> i32 {
        self.call_function(id, arguments)
    }
}

impl ExpressionEnvironment for BattleExpressionResolver<'_> {
    fn resolve(&self, name: &str) -> Option<Function> {
        resolve(self.world, name)
    }

    fn constant(&self, name: &str) -> Option<i32> {
        constant(name)
    }

    fn call(&mut self, _id: i32, _arguments: &[i32]) -> i32 {
        unreachable!("a resolver compiles; BattleExpressionEnvironment evaluates")
    }
}
