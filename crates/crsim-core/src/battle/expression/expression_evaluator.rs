//! A stack machine over i32: arithmetic wraps, division truncates, a division or modulo by zero
//! yields 0, and neither `&&` nor `||` short-circuits. The answer is the bottom of the stack.

use super::builtins;
use super::expression::{self as op, Expression};
use super::expression_environment::ExpressionEnvironment;

pub fn evaluate<E: ExpressionEnvironment + ?Sized>(
    expression: &Expression,
    environment: &mut E,
) -> i32 {
    let code = expression.code();
    if code.is_empty() {
        return 0;
    }
    if code.len() == 2 && code[0] == op::PUSH {
        return code[1];
    }
    let depth = usize::try_from(expression.max_depth().max(1)).expect("depth is positive");
    let mut small = [0i32; 16];
    let mut large = Vec::new();
    let stack: &mut [i32] = if depth <= small.len() {
        &mut small[..depth]
    } else {
        large.resize(depth, 0);
        &mut large
    };
    let mut top = 0usize;
    let mut i = 0usize;
    while i < code.len() {
        let word = code[i];
        match word {
            op::PUSH => {
                stack[top] = code[i + 1];
                top += 1;
                i += 2;
            }
            op::BUILTIN | op::CALL => {
                let id = code[i + 1];
                let count = usize::try_from(code[i + 2]).expect("argument count is negative");
                let arguments = &stack[top - count..top];
                let result = if word == op::BUILTIN {
                    builtins::call(id, arguments)
                } else {
                    environment.call(id, arguments)
                };
                top -= count;
                stack[top] = result;
                top += 1;
                i += 3;
            }
            op::NEGATE => {
                stack[top - 1] = stack[top - 1].wrapping_neg();
                i += 1;
            }
            op::NOT => {
                stack[top - 1] = i32::from(stack[top - 1] == 0);
                i += 1;
            }
            _ => {
                top -= 1;
                let right = stack[top];
                stack[top - 1] = apply(word, stack[top - 1], right);
                i += 1;
            }
        }
    }
    stack[0]
}

/// One binary opcode on two values; panics on any other word.
pub fn apply(word: i32, a: i32, b: i32) -> i32 {
    match word {
        op::ADD => a.wrapping_add(b),
        op::SUBTRACT => a.wrapping_sub(b),
        op::MULTIPLY => a.wrapping_mul(b),
        op::DIVIDE => {
            if b == 0 {
                0
            } else {
                a.wrapping_div(b)
            }
        }
        op::MODULO => {
            if b == 0 {
                0
            } else {
                a.wrapping_rem(b)
            }
        }
        op::LESS => i32::from(a < b),
        op::LESS_OR_EQUAL => i32::from(a <= b),
        op::GREATER => i32::from(a > b),
        op::GREATER_OR_EQUAL => i32::from(a >= b),
        op::EQUAL => i32::from(a == b),
        op::NOT_EQUAL => i32::from(a != b),
        op::AND => i32::from(a != 0 && b != 0),
        op::OR => i32::from(a != 0 || b != 0),
        _ => panic!("not a binary opcode: {word}"),
    }
}
