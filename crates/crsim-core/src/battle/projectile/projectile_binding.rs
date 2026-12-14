//! The ActionBinding a projectile's action rows compile against: the ping-pong distance and the
//! battle's variables, nothing else. Its anonymous ExpressionEnvironment is `ProjectileEnvironment`.

use std::sync::LazyLock;

use crate::battle::action::functions::{BindingKind, Bound, BoundExpression, IntSupplier, LongSupplier};
use crate::battle::data::action_binding::ActionBinding;
use crate::battle::data::client_17_456;
use crate::battle::unit::battle_expression_environment::TARGET_IN_RANGE;
use crate::battle::data::failure::{Built, Failure};
use crate::battle::expression::battle_functions;
use crate::battle::expression::expression_compiler;
use crate::battle::expression::expression_environment::{ExpressionEnvironment, Function};
use crate::battle::projectile::projectile_entity;
use crate::battle::spawn::spawn_host;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

/// The id a variable's key is added to, above every function id.
pub const VARIABLE_BASE: i32 = 20000;

static PINGPONG_DISTANCE: LazyLock<i32> =
    LazyLock::new(|| battle_functions::id("get_ping_pong_projectile_distance"));
static X: LazyLock<i32> = LazyLock::new(|| battle_functions::id("x"));
static Y: LazyLock<i32> = LazyLock::new(|| battle_functions::id("y"));

/// libg Expression_callFunction 0x129b968 cases 0x31/0x32 on a projectile (vt+0x1a0 is 1): the x/y
/// of the object at +0x130, -1 with none. Ids below VARIABLE_BASE, clear of the hashed function ids.
const TARGET_X: i32 = 9_100;
const TARGET_Y: i32 = 9_101;

fn target_point(w: &BattleWorld, projectile: EntityRef, x: bool) -> i32 {
    let p = w.proj(projectile);
    match p.target.or(p.area_target).filter(|&t| w.live_object(w.base_id(t)).is_some()) {
        Some(t) if x => spawn_host::x(w, t),
        Some(t) => spawn_host::y(w, t),
        None => -1,
    }
}

pub fn pingpong_distance() -> i32 {
    *PINGPONG_DISTANCE
}

/// Holds `world` and `projectile`; `environment` is built per call (`environment()`).
pub struct ProjectileBinding<'a> {
    pub w: &'a BattleWorld,
    pub projectile: EntityRef,
}

impl<'a> ProjectileBinding<'a> {
    pub fn new(w: &'a BattleWorld, projectile: EntityRef) -> Self {
        ProjectileBinding { w, projectile }
    }

    pub fn environment(&self) -> ProjectileEnvironment<'a> {
        ProjectileEnvironment {
            w: self.w,
            projectile: self.projectile,
        }
    }
}

impl ActionBinding for ProjectileBinding<'_> {
    fn expression(&self, text: &str) -> Built<IntSupplier> {
        let environment = self.environment();
        let expression = match expression_compiler::compile(text, Some(&environment)) {
            Ok(expression) => expression,
            Err(_) => {
                return Err(Failure::unsupported(format!(
                    "{} is a projectile, whose expressions answer only \
                     get_ping_pong_projectile_distance and the battle's variables, not the \
                     expression: {}",
                    self.w.proj(self.projectile).name(),
                    text
                )));
            }
        };
        Ok(IntSupplier::Expr(BoundExpression {
            text: text.to_owned(),
            bound: Some(Bound {
                expression,
                owner: self.projectile,
                kind: BindingKind::Projectile,
            }),
        }))
    }

    fn variable_key(&self, variable: &str) -> Built<i32> {
        self.w.declared_variable(variable)
    }

    fn tags(&self) -> LongSupplier {
        LongSupplier::Zero
    }
}

pub struct ProjectileEnvironment<'a> {
    pub w: &'a BattleWorld,
    pub projectile: EntityRef,
}

impl ProjectileEnvironment<'_> {
    /// 17.456: a reaction built on a projectile (Valkyrie_crazy_2_throw_axe on a spark's parent) reads its
    /// point, and like an area effect it has no target in range.
    fn reads_point(&self) -> bool {
        self.w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()))
    }
}

impl ExpressionEnvironment for ProjectileEnvironment<'_> {
    fn resolve(&self, symbol: &str) -> Option<Function> {
        if self.reads_point() && symbol == "target_in_range" {
            return Some(Function::new(TARGET_IN_RANGE, 1, 1));
        }
        if self.reads_point() && (symbol == "target_x" || symbol == "target_y") {
            let id = if symbol == "target_x" { TARGET_X } else { TARGET_Y };
            return Some(Function::new(id, 0, 0));
        }
        if let Some(entry) = battle_functions::by_name(symbol) {
            let point = self.reads_point() && (entry.id == *X || entry.id == *Y);
            return if entry.id == *PINGPONG_DISTANCE || point {
                Some(Function::new(entry.id, entry.min_arguments, entry.max_arguments))
            } else {
                None
            };
        }
        // world.variableKey(symbol) is a plain map read; BattleWorld::variable_key takes &mut.
        self.w
            .variable_keys
            .get(symbol)
            .map(|key| Function::new(VARIABLE_BASE + key, 0, 0))
    }

    fn call(&mut self, id: i32, _arguments: &[i32]) -> i32 {
        if id >= VARIABLE_BASE {
            return projectile_entity::variable(self.w, self.projectile, id - VARIABLE_BASE);
        }
        let p = self.w.proj(self.projectile);
        match id {
            TARGET_IN_RANGE => 0,
            TARGET_X | TARGET_Y => target_point(self.w, self.projectile, id == TARGET_X),
            _ if id == *X => p.x,
            _ if id == *Y => p.y,
            _ => p.pingpong_distance,
        }
    }
}
