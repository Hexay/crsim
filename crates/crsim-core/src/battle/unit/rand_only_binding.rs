//! The binding of an object that stands in for one (a spell's row): its expressions may call only
//! rand. The anonymous `randOnly` environment is `RandOnlyResolver` (compile) and
//! `RandOnlyEnvironment` (evaluate, drawing from the world's random).
use crate::battle::action::functions::{BindingKind, Bound, BoundExpression, IntSupplier, LongSupplier};
use crate::battle::data::action_binding::ActionBinding;
use crate::battle::data::failure::{Built, Failure};
use crate::battle::expression::battle_functions;
use crate::battle::expression::expression_compiler;
use crate::battle::expression::expression_environment::{ExpressionEnvironment, Function};
use crate::pathfinding::grid_entities::EntityRef;

use super::battle_world::BattleWorld;

/// A short-lived host over the world, as `w.binding(..)` hands it to an action row's build.
/// `owner` is the object it stands in for, which a `Bound` names (evaluation reads
/// only the world's random).
pub struct RandOnlyBinding<'a> {
    pub world: &'a BattleWorld,
    pub name: String,
    pub owner: EntityRef,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RandOnlyResolver;

pub struct RandOnlyEnvironment<'a> {
    pub world: &'a mut BattleWorld,
}

pub fn resolve(symbol: &str) -> Option<Function> {
    let rand = battle_functions::by_name("rand").expect("rand is a battle function");
    rand.name
        .eq_ignore_ascii_case(symbol)
        .then(|| Function::new(rand.id, rand.min_arguments, rand.max_arguments))
}

impl ExpressionEnvironment for RandOnlyResolver {
    fn resolve(&self, name: &str) -> Option<Function> {
        resolve(name)
    }

    fn call(&mut self, _id: i32, _arguments: &[i32]) -> i32 {
        unreachable!("a resolver compiles; RandOnlyEnvironment evaluates")
    }
}

impl ExpressionEnvironment for RandOnlyEnvironment<'_> {
    fn resolve(&self, name: &str) -> Option<Function> {
        resolve(name)
    }

    fn call(&mut self, _id: i32, arguments: &[i32]) -> i32 {
        self.world.random.next(arguments[0], "RandOnlyBinding$1.call:57")
    }
}

impl ActionBinding for RandOnlyBinding<'_> {
    /// Compiles against `RandOnlyResolver`; a compile error is a refusal
    /// "<name> stands in for an object and answers only rand, not the expression: <text>".
    fn expression(&self, text: &str) -> Built<IntSupplier> {
        let Ok(expression) = expression_compiler::compile(text, Some(&RandOnlyResolver)) else {
            return Err(Failure::unsupported(format!(
                "{} stands in for an object and answers only rand, not the expression: {text}",
                self.name
            )));
        };
        Ok(IntSupplier::Expr(BoundExpression {
            text: text.to_owned(),
            bound: Some(Bound { expression, owner: self.owner, kind: BindingKind::RandOnly }),
        }))
    }

    fn variable_key(&self, name: &str) -> Built<i32> {
        self.world.declared_variable(name)
    }

    fn tags(&self) -> LongSupplier {
        LongSupplier::Zero
    }
}
