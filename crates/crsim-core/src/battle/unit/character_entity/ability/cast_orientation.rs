//! Client 17.456 CastOrientationAngleExpression: entering the cast turns the caster to the angle
//! its ability row names (libg Character_castOrientation 0x12a5914, from setState case 10).
//! The facing is logic: the avoidance pass queries one facing vector ahead (0x130060c).

use crate::battle::expression::{expression_compiler, expression_evaluator};
use crate::battle::unit::battle_expression_environment::{
    BattleExpressionEnvironment, BattleExpressionResolver,
};
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::r#move::movement_state::MovementState;

pub fn cast_orientation(w: &mut BattleWorld, me: EntityRef) {
    let Some(text) = w.ch(me).entity.data.ability.as_ref().and_then(|a| a.cast_orientation.clone()) else {
        return;
    };
    let expression = {
        let resolver = BattleExpressionResolver { context: me, world: w };
        expression_compiler::compile(&text, Some(&resolver)).unwrap_or_else(|e| panic!("{e}"))
    };
    let angle = expression_evaluator::evaluate(&expression, &mut BattleExpressionEnvironment { context: me, world: w });
    if angle < 0 {
        return;
    }
    let mut facing = [
        fixed_math::div(fixed_math::sine1024(angle + 90), 4),
        fixed_math::div(fixed_math::sine1024(angle), 4),
    ];
    fixed_math::normalize(&mut facing, MovementState::DIRECTION_SCALE);
    let view = &mut w.ch_mut(me).entity.view;
    view.dir_x = facing[0];
    view.dir_y = facing[1];
}
