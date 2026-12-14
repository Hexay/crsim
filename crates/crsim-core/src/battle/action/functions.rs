//! The function values an action tree holds, as closed enums, each serialized by its census name.

use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};

use crate::battle::expression::expression::Expression;
use crate::battle::expression::expression_evaluator::evaluate;
use crate::battle::projectile::projectile_binding::ProjectileEnvironment;
use crate::battle::unit::area_effect_binding::AreaEffectEnvironment;
use crate::battle::unit::battle_expression_environment::BattleExpressionEnvironment;
use crate::battle::unit::buff_component;
use crate::battle::unit::rand_only_binding::RandOnlyEnvironment;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

/// Which ActionBinding compiled an expression, so which environment evaluates it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BindingKind {
    /// `BattleWorld.binding(owner)`: a BattleExpressionEnvironment on the world entity.
    #[default]
    World,
    /// `AreaEffectBinding`.
    AreaEffect,
    /// `ProjectileBinding`.
    Projectile,
    /// `RandOnlyBinding` (ActionOwnerEntity's).
    RandOnly,
}

/// What a runtime binding compiled: the expression and the entity it evaluates against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bound {
    pub expression: Expression,
    pub owner: EntityRef,
    pub kind: BindingKind,
}

/// An expression column compiled for the entity the tree is built for. `bound` is None for a
/// binding that keeps the text only (the census's), which cannot be evaluated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundExpression {
    pub text: String,
    pub bound: Option<Bound>,
}

impl BoundExpression {
    pub fn text_only(text: &str) -> Self {
        BoundExpression {
            text: text.to_owned(),
            bound: None,
        }
    }
}

/// `IntSupplier`. An `owner` of None is the census binding's, which cannot be evaluated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntSupplier {
    /// `() -> constant`.
    Const(i32),
    /// `binding.expression(text)`.
    Expr(BoundExpression),
    /// `binding.spawnRate()`: the owner's spawn rate as its buffs make it.
    SpawnRate(Option<EntityRef>),
    /// `() -> binding.hitSpeed().applyAsInt(base)`.
    HitSpeedOf(i32, Option<EntityRef>),
    /// `world::tick` (WorldEntity.actionClock): the battle tick as it stands.
    WorldTick,
    /// `BattleWorld::step_tick`: ActionSoulDrain's clock (libg 0x12e7f50), which runs through Augment pauses.
    StepTick,
    /// Tests: an ad-hoc gate (battle_action::probe).
    #[cfg(test)]
    Probe(crate::battle::action::battle_action::probe::ProbeGate),
}

/// `LongSupplier`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LongSupplier {
    /// `binding.tags()`: the owner's tag word as it stands.
    OwnerTags(Option<EntityRef>),
    /// `() -> 0`: the tag word of an area effect's, a projectile's or an action owner's binding.
    Zero,
}

/// `IntUnaryOperator`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntUnaryOperator {
    /// `IntUnaryOperator.identity()`.
    Identity,
    /// `binding.hitSpeed()`: what the owner's buffs make of a hit speed step.
    HitSpeed(Option<EntityRef>),
}

impl IntSupplier {
    pub fn get_as_int(&self, w: &mut BattleWorld) -> i32 {
        match self {
            IntSupplier::Const(v) => *v,
            IntSupplier::Expr(e) => e.evaluate(w),
            IntSupplier::SpawnRate(owner) => buff_component::spawn_rate(w, bound_owner(*owner)),
            IntSupplier::HitSpeedOf(base, owner) => {
                IntUnaryOperator::HitSpeed(*owner).apply_as_int(w, *base)
            }
            IntSupplier::WorldTick => w.tick(),
            IntSupplier::StepTick => w.step_tick(),
            #[cfg(test)]
            IntSupplier::Probe(gate) => gate.get_as_int(w),
        }
    }

    /// The value with an expression read on `owner` instead of the entity it was built for.
    pub fn get_as_int_on(&self, w: &mut BattleWorld, owner: EntityRef, kind: BindingKind) -> i32 {
        match self {
            IntSupplier::Expr(BoundExpression { text, bound: Some(b) }) => BoundExpression {
                text: text.clone(),
                bound: Some(Bound { expression: b.expression.clone(), owner, kind }),
            }
            .evaluate(w),
            _ => self.get_as_int(w),
        }
    }
}

impl BoundExpression {
    /// `() -> ExpressionEvaluator.evaluate(expression, environment)`: a fresh environment per
    /// evaluation (BattleWorld :488), or the binding's own (AreaEffect, Projectile, RandOnly).
    pub fn evaluate(&self, w: &mut BattleWorld) -> i32 {
        let Some(bound) = &self.bound else {
            panic!("the census binding's expression {} is never evaluated", self.text)
        };
        let expression = &bound.expression;
        match bound.kind {
            BindingKind::World => evaluate(
                expression,
                &mut BattleExpressionEnvironment {
                    context: bound.owner,
                    world: w,
                },
            ),
            BindingKind::AreaEffect => evaluate(
                expression,
                &mut AreaEffectEnvironment {
                    w,
                    area: bound.owner,
                },
            ),
            BindingKind::Projectile => evaluate(
                expression,
                &mut ProjectileEnvironment {
                    w,
                    projectile: bound.owner,
                },
            ),
            BindingKind::RandOnly => evaluate(expression, &mut RandOnlyEnvironment { world: w }),
        }
    }
}

/// The owner a runtime binding's supplier reads; None is the census binding's.
fn bound_owner(owner: Option<EntityRef>) -> EntityRef {
    owner.expect("the census binding's suppliers are never evaluated")
}

impl LongSupplier {
    pub fn get_as_long(&self, w: &mut BattleWorld) -> i64 {
        match self {
            LongSupplier::OwnerTags(owner) => w.we(bound_owner(*owner)).view.flags,
            LongSupplier::Zero => 0,
        }
    }
}

impl IntUnaryOperator {
    pub fn apply_as_int(&self, w: &mut BattleWorld, base: i32) -> i32 {
        match self {
            IntUnaryOperator::Identity => base,
            IntUnaryOperator::HitSpeed(owner) => w.we(bound_owner(*owner)).buffs.hit_speed(base),
        }
    }
}

fn function<S: Serializer>(s: S, name: &str, value: Option<i32>) -> Result<S::Ok, S::Error> {
    let mut m = s.serialize_map(None)?;
    m.serialize_entry("$fn", name)?;
    if let Some(v) = value {
        m.serialize_entry("value", &v)?;
    }
    m.end()
}

impl Serialize for IntSupplier {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            IntSupplier::Const(v) => function(s, "const", Some(*v)),
            IntSupplier::Expr(e) => {
                let mut m = s.serialize_map(Some(1))?;
                m.serialize_entry("$expr", &e.text)?;
                m.end()
            }
            IntSupplier::SpawnRate(_) => function(s, "spawnRate", None),
            IntSupplier::HitSpeedOf(v, _) => function(s, "hitSpeedOf", Some(*v)),
            // Only runs hold it, and the census writes no runs; CensusJson would evaluate it to a const.
            IntSupplier::WorldTick => function(s, "worldTick", None),
            IntSupplier::StepTick => function(s, "stepTick", None),
            #[cfg(test)]
            IntSupplier::Probe(_) => function(s, "probe", None),
        }
    }
}

impl Serialize for LongSupplier {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            LongSupplier::OwnerTags(_) => function(s, "ownerTags", None),
            LongSupplier::Zero => function(s, "const", Some(0)),
        }
    }
}

impl Serialize for IntUnaryOperator {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            IntUnaryOperator::Identity => function(s, "identity", None),
            IntUnaryOperator::HitSpeed(_) => function(s, "hitSpeed", None),
        }
    }
}
