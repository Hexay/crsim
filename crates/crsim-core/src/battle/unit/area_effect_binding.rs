//! An area effect as the context of its actions' expressions. Compiling needs only the symbols
//! (`AreaEffectSymbols`, world-free); evaluating needs the world (`AreaEffectEnvironment`).

use std::sync::LazyLock;

use crate::battle::action::action_context;
use crate::battle::action::action_holder;
use crate::battle::action::functions::{BindingKind, Bound, BoundExpression, IntSupplier, LongSupplier};
use crate::battle::data::action_binding::ActionBinding;
use crate::battle::data::failure::{Built, Failure};
use crate::battle::expression::battle_functions;
use crate::battle::expression::expression_compiler;
use crate::battle::expression::expression_environment::{ExpressionEnvironment, Function};
use crate::battle::data::client_17_456;
use crate::battle::unit::area_effect_entity;
use crate::battle::unit::battle_expression_environment::{
    AS_INT, DATA_ROW_BASE, GAME_TAG_BASE, SELF, TARGET_IN_RANGE, VARIABLE_BASE,
};
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

static X: LazyLock<i32> = LazyLock::new(|| battle_functions::id("x"));
static Y: LazyLock<i32> = LazyLock::new(|| battle_functions::id("y"));
static TEAM_INDEX: LazyLock<i32> = LazyLock::new(|| battle_functions::id("team_index"));
static TEAM_Y_DIRECTION: LazyLock<i32> = LazyLock::new(|| battle_functions::id("team_y_direction"));
static MAP_WIDTH: LazyLock<i32> = LazyLock::new(|| battle_functions::id("map_width"));
static MAP_HEIGHT: LazyLock<i32> = LazyLock::new(|| battle_functions::id("map_height"));
static RAND: LazyLock<i32> = LazyLock::new(|| battle_functions::id("rand"));
static COLLISION_RADIUS: LazyLock<i32> = LazyLock::new(|| battle_functions::id("collision_radius"));
static IS_CONTAINED_BY_CIRCLE: LazyLock<i32> =
    LazyLock::new(|| battle_functions::id("is_contained_by_circle"));

/// The `ANSWERED` set (membership only).
fn answered(id: i32) -> bool {
    [
        *X,
        *Y,
        *TEAM_INDEX,
        *TEAM_Y_DIRECTION,
        *MAP_WIDTH,
        *MAP_HEIGHT,
        *RAND,
        *COLLISION_RADIUS,
        *IS_CONTAINED_BY_CIRCLE,
    ]
    .contains(&id)
}

const AS_INT_NO_DEFAULT: i32 = -1;

/// A short-lived host over the world, as `AreaEffectEntity.binding()` hands it to a row's build.
#[derive(Clone, Copy)]
pub struct AreaEffectBinding<'a> {
    pub w: &'a BattleWorld,
    pub area: EntityRef,
}

/// The compile-time half of the area effect's `environment`: `resolve` and `constant`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AreaEffectSymbols;

impl AreaEffectSymbols {
    pub fn resolve(&self, symbol: &str) -> Option<Function> {
        if symbol.eq_ignore_ascii_case("as_int") {
            return Some(Function::new(AS_INT, 1, 2));
        }
        if let Some(entry) = battle_functions::by_name(symbol) {
            return if answered(entry.id) {
                Some(Function::new(entry.id, entry.min_arguments, entry.max_arguments))
            } else {
                None
            };
        }
        if symbol == "self" { Some(Function::new(SELF, 0, 0)) } else { None }
    }

    pub fn constant(&self, name: &str) -> Option<i32> {
        name.strip_prefix('#').map(action_context::key)
    }
}

/// The evaluating half of the area effect's `environment`: `call` answers against the world.
pub struct AreaEffectEnvironment<'a> {
    pub w: &'a mut BattleWorld,
    pub area: EntityRef,
}

impl ExpressionEnvironment for AreaEffectEnvironment<'_> {
    fn resolve(&self, name: &str) -> Option<Function> {
        AreaEffectSymbols.resolve(name)
    }

    fn constant(&self, name: &str) -> Option<i32> {
        AreaEffectSymbols.constant(name)
    }

    fn call(&mut self, id: i32, arguments: &[i32]) -> i32 {
        answer(self.w, self.area, id, arguments)
    }
}

/// Client 17.456's symbols: an area effect's expressions also read the battle's variables (the
/// BarbarianKing pull area's lock and pull durations); 16.635 data never names one there.
struct VariableSymbols<'a> {
    w: &'a BattleWorld,
}

impl ExpressionEnvironment for VariableSymbols<'_> {
    fn resolve(&self, name: &str) -> Option<Function> {
        if name == "target_in_range" {
            return Some(Function::new(TARGET_IN_RANGE, 1, 1));
        }
        AreaEffectSymbols.resolve(name).or_else(|| {
            if let Some(key) = self.w.variable_key(name) {
                return Some(Function::new(VARIABLE_BASE + key, 0, 0));
            }
            // libg LogicActionExprEvalEnv resolves a game tag for any context object (Vines_Respawn_Interval).
            let tag = *self.w.game_tag_index.get(name)?;
            Some(Function::new(GAME_TAG_BASE + tag, 0, 0))
        })
    }

    fn constant(&self, name: &str) -> Option<i32> {
        AreaEffectSymbols.constant(name)
    }

    fn call(&mut self, _id: i32, _arguments: &[i32]) -> i32 {
        panic!("an area effect's expressions are compiled without the world, never called")
    }
}

impl ExpressionEnvironment for AreaEffectSymbols {
    fn resolve(&self, name: &str) -> Option<Function> {
        AreaEffectSymbols::resolve(self, name)
    }

    fn constant(&self, name: &str) -> Option<i32> {
        AreaEffectSymbols::constant(self, name)
    }

    fn call(&mut self, _id: i32, _arguments: &[i32]) -> i32 {
        panic!("an area effect's expressions are compiled without the world, never called")
    }
}

pub fn answer(w: &mut BattleWorld, area: EntityRef, id: i32, arguments: &[i32]) -> i32 {
    if id == *X {
        return w.aoe(area).x;
    }
    if id == *Y {
        return w.aoe(area).y;
    }
    if id == *TEAM_INDEX {
        return w.aoe(area).side & 1;
    }
    if id == *TEAM_Y_DIRECTION {
        return if arguments[0] == 0 { -1 } else { 1 };
    }
    if id == *MAP_WIDTH {
        return w.tile_map.width() * CELL_UNITS;
    }
    if id == *MAP_HEIGHT {
        return w.tile_map.height() * CELL_UNITS;
    }
    if id == *RAND {
        return w.random.next(arguments[0], "AreaEffectBinding.answer:145");
    }
    if id == *COLLISION_RADIUS {
        return w.aoe(area).radius();
    }
    if id == *IS_CONTAINED_BY_CIRCLE {
        return contained_by_circle(w, area, arguments[0], arguments[1], arguments[2]);
    }
    if id == SELF {
        return w.base_id(area);
    }
    if id == AS_INT {
        return as_int(w, area, arguments);
    }
    // 17.456 (recorded battles read Valkyrie_crazy_2_throw_axe on Zap, Lightning, Poison): no target.
    if id == TARGET_IN_RANGE {
        return 0;
    }
    if (VARIABLE_BASE..DATA_ROW_BASE).contains(&id) {
        return area_effect_entity::variable(w, area, id - VARIABLE_BASE);
    }
    // An area effect's only tags are those its own actions set.
    if (GAME_TAG_BASE..VARIABLE_BASE).contains(&id) {
        let mask = w.game_tag_masks[(id - GAME_TAG_BASE) as usize];
        return i32::from((mask & !w.aoe(area).action_holder.tags()) == 0);
    }
    panic!("an area effect does not answer {id}")
}

pub fn contained_by_circle(w: &BattleWorld, area: EntityRef, radius: i32, x: i32, y: i32) -> i32 {
    let a = w.aoe(area);
    let left = radius - a.radius();
    if left < 0 {
        return 0;
    }
    if fixed_math::guarded_sum_of_squares(x - a.x, y - a.y) <= left.wrapping_mul(left) { 1 } else { 0 }
}

pub fn as_int(w: &mut BattleWorld, area: EntityRef, arguments: &[i32]) -> i32 {
    let context = action_holder::current_context(w, area).or_else(|| action_holder::active_context(w));
    let Some(context) = context else {
        crate::refuse!(
            "as_int on {} with no action context, which is not established",
            w.aoe(area).name.as_deref().unwrap_or("null")
        );
    };
    if let Some(value) = w.context(context).read(arguments[0]) {
        return value;
    }
    if arguments.len() == 2 { arguments[1] } else { AS_INT_NO_DEFAULT }
}

impl ActionBinding for AreaEffectBinding<'_> {
    /// Compiles against `AreaEffectSymbols`,
    /// the supplier evaluates through `AreaEffectEnvironment`.
    fn expression(&self, text: &str) -> Built<IntSupplier> {
        let client_17_456 = self.w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()));
        let compiled = if client_17_456 {
            expression_compiler::compile(text, Some(&VariableSymbols { w: self.w }))
        } else {
            expression_compiler::compile(text, Some(&AreaEffectSymbols))
        };
        let expression = match compiled {
            Ok(expression) => expression,
            Err(_) => {
                return Err(Failure::unsupported(format!(
                    "{} is an area effect, whose expressions answer only x, y, team_index, \
                     team_y_direction, map_width, map_height, rand, collision_radius, is_contained_by_circle, \
                     self and as_int, not the expression: {text}",
                    self.w.aoe(self.area).name.as_deref().unwrap_or("null")
                )));
            }
        };
        Ok(IntSupplier::Expr(BoundExpression {
            text: text.to_owned(),
            bound: Some(Bound {
                expression,
                owner: self.area,
                kind: BindingKind::AreaEffect,
            }),
        }))
    }

    fn variable_key(&self, name: &str) -> Built<i32> {
        self.w.declared_variable(name)
    }

    /// `() -> 0`.
    fn tags(&self) -> LongSupplier {
        LongSupplier::Zero
    }
}
