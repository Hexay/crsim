//! The world's action runtime: adopted trees, context boards, run serials, and `binding(owner)`,
//! the ActionBinding a world entity's rows compile against.
use std::sync::Arc;

use super::BattleWorld;
use crate::battle::action::action_context::{ActionContext, ContextRef};
use crate::battle::action::action_ref::{ActionRef, TreeId};
use crate::battle::action::battle_action::{ActionId, ActionTree, InTree};
use crate::battle::action::functions::{
    BindingKind, Bound, BoundExpression, IntSupplier, IntUnaryOperator, LongSupplier,
};
use crate::battle::expression::expression_compiler;
use crate::battle::unit::battle_expression_environment::BattleExpressionResolver;
use crate::battle::data::action_binding::ActionBinding;
use crate::battle::data::client_17_456;
use crate::battle::data::failure::Built;
use crate::pathfinding::grid_entities::EntityRef;

impl BattleWorld {
    pub fn binding(&self, owner: EntityRef) -> WorldBinding<'_> {
        WorldBinding { w: self, owner }
    }

    /// Takes a built tree into the world; its actions are then `ActionRef`s.
    pub fn adopt(&mut self, built: InTree<ActionId>) -> ActionRef {
        let tree = self.adopt_tree(built.tree);
        ActionRef::new(tree, built.value)
    }

    /// Takes a built tree into the world, for a value (a DamageType) whose actions are bare ids in it.
    pub fn adopt_tree(&mut self, tree: ActionTree) -> TreeId {
        let id = TreeId(u32::try_from(self.trees.len()).expect("fewer than 2^32 trees"));
        self.trees.push(Arc::new(tree));
        id
    }

    /// An adopted tree, cloned out so a caller can read it across calls that take `w`.
    pub fn tree(&self, tree: TreeId) -> Arc<ActionTree> {
        self.trees[tree.0 as usize].clone()
    }

    /// The serial of the next ActionInstance.
    pub fn next_serial(&mut self) -> u32 {
        let serial = self.next_instance_serial;
        self.next_instance_serial += 1;
        serial
    }

    /// A fresh, empty context (`new ActionContext()`).
    pub fn new_context(&mut self) -> ContextRef {
        let r = ContextRef(u32::try_from(self.contexts.len()).expect("fewer than 2^32 contexts"));
        self.contexts.push(ActionContext::default());
        r
    }

    pub fn context(&self, r: ContextRef) -> &ActionContext {
        &self.contexts[r.0 as usize]
    }

    pub fn context_mut(&mut self, r: ContextRef) -> &mut ActionContext {
        &mut self.contexts[r.0 as usize]
    }
}

/// The anonymous ActionBinding of `BattleWorld.binding(owner)`.
pub struct WorldBinding<'a> {
    pub w: &'a BattleWorld,
    pub owner: EntityRef,
}

impl ActionBinding for WorldBinding<'_> {
    fn expression(&self, text: &str) -> Built<IntSupplier> {
        let resolver = BattleExpressionResolver {
            context: self.owner,
            world: self.w,
        };
        // 16.635 lets the compiler's error through uncaught; 17.456 refuses (libg knows every symbol).
        let expression = expression_compiler::compile(text, Some(&resolver)).unwrap_or_else(|e| {
            if self.w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version())) {
                crate::refuse!("the expression {text} is not modelled: {e}");
            }
            panic!("ExpressionError: {e}")
        });
        Ok(IntSupplier::Expr(BoundExpression {
            text: text.to_owned(),
            bound: Some(Bound {
                expression,
                owner: self.owner,
                kind: BindingKind::World,
            }),
        }))
    }

    fn variable_key(&self, name: &str) -> Built<i32> {
        self.w.declared_variable(name)
    }

    fn tags(&self) -> LongSupplier {
        LongSupplier::OwnerTags(Some(self.owner))
    }

    fn spawn_rate(&self) -> IntSupplier {
        IntSupplier::SpawnRate(Some(self.owner))
    }

    fn hit_speed(&self) -> IntUnaryOperator {
        IntUnaryOperator::HitSpeed(Some(self.owner))
    }
}
