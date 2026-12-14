//! What an expression's symbols mean. The compiler asks the environment before the builtins, so an
//! environment name shadows a builtin of the same spelling.

/// A function the environment offers: its call id and the fewest and most arguments it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Function {
    pub id: i32,
    pub min_arguments: i32,
    pub max_arguments: i32,
}

impl Function {
    pub const fn new(id: i32, min_arguments: i32, max_arguments: i32) -> Self {
        Function {
            id,
            min_arguments,
            max_arguments,
        }
    }
}

pub trait ExpressionEnvironment {
    /// The function a symbol names, matched as the environment matches names.
    fn resolve(&self, name: &str) -> Option<Function>;

    /// The value a symbol naming no function stands for, fixed at compile time (a context key's
    /// `#name`); asked after the functions and before the builtins.
    fn constant(&self, _name: &str) -> Option<i32> {
        None
    }

    /// Calls a function with its arguments in the order they were written.
    fn call(&mut self, id: i32, arguments: &[i32]) -> i32;
}
