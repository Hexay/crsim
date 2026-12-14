//! One compiled expression: its opcode words and the deepest its value stack goes. PUSH is
//! followed by its value, BUILTIN and CALL by an id and an argument count; the rest stand alone.

use std::fmt;

pub const PUSH: i32 = 1;
pub const BUILTIN: i32 = 2;
pub const CALL: i32 = 3;
pub const ADD: i32 = 4;
pub const SUBTRACT: i32 = 5;
pub const MULTIPLY: i32 = 6;
pub const DIVIDE: i32 = 7;
pub const MODULO: i32 = 8;
pub const LESS: i32 = 9;
pub const LESS_OR_EQUAL: i32 = 10;
pub const GREATER: i32 = 11;
pub const GREATER_OR_EQUAL: i32 = 12;
pub const EQUAL: i32 = 13;
pub const NOT_EQUAL: i32 = 14;
pub const NEGATE: i32 = 15;
pub const NOT: i32 = 16;
pub const AND: i32 = 17;
pub const OR: i32 = 18;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Expression {
    code: Vec<i32>,
    max_depth: i32,
}

impl Expression {
    pub fn new(code: Vec<i32>, max_depth: i32) -> Self {
        Expression { code, max_depth }
    }

    pub fn code(&self) -> &[i32] {
        &self.code
    }

    pub fn max_depth(&self) -> i32 {
        self.max_depth
    }
}

impl fmt::Display for Expression {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let words: Vec<String> = self.code.iter().map(i32::to_string).collect();
        write!(
            f,
            "Expression[{}] depth {}",
            words.join(", "),
            self.max_depth
        )
    }
}
