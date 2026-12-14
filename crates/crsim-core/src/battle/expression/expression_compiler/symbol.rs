//! The compiler's symbols: environment functions, environment constants, builtins, and calls.

use super::{ExpressionCompiler, Node, Parse};
use crate::battle::expression::builtins;
use crate::battle::expression::expression as op;
use crate::battle::expression::expression_error::ExpressionError;

impl ExpressionCompiler<'_> {
    /// A function of the environment, asked first, then a constant it fixes, then a builtin.
    pub(super) fn symbol(&mut self, name: &str) -> Parse<Node> {
        let parenthesised = self.at("(");
        let arguments = if parenthesised {
            self.arguments()?
        } else {
            Vec::new()
        };
        let wrong = || ExpressionError(format!("Wrong number of arguments for {name}"));
        let count = i32::try_from(arguments.len()).expect("argument count fits i32");
        if let Some(function) = self.environment.and_then(|e| e.resolve(name)) {
            if count < function.min_arguments || count > function.max_arguments {
                return Err(wrong());
            }
            return Ok(call(arguments, op::CALL, function.id));
        }
        // Never folded into what surrounds it.
        if let Some(constant) = self.environment.and_then(|e| e.constant(name)) {
            if !arguments.is_empty() {
                return Err(wrong());
            }
            return Ok(Node {
                code: vec![op::PUSH, constant],
                constant: None,
            });
        }
        if let Some(builtin) = builtins::resolve(name) {
            if !parenthesised || count != builtin.arguments {
                return Err(wrong());
            }
            let values: Option<Vec<i32>> = arguments.iter().map(|a| a.constant).collect();
            if let (true, Some(values)) = (self.fold, values) {
                return Ok(Node::of(builtins::call(builtin.id, &values)));
            }
            return Ok(call(arguments, op::BUILTIN, builtin.id));
        }
        Err(ExpressionError(format!("Unknown symbol {name}")))
    }

    fn arguments(&mut self) -> Parse<Vec<Node>> {
        self.expect("(")?;
        let mut arguments = Vec::new();
        if self.at(")") {
            self.advance()?;
            return Ok(arguments);
        }
        arguments.push(self.or()?);
        while self.at(",") {
            self.advance()?;
            arguments.push(self.or()?);
        }
        self.expect(")")?;
        Ok(arguments)
    }
}

fn call(arguments: Vec<Node>, word: i32, id: i32) -> Node {
    let count = i32::try_from(arguments.len()).expect("argument count fits i32");
    let mut code: Vec<i32> = arguments.into_iter().flat_map(|a| a.code).collect();
    code.extend([word, id, count]);
    Node {
        code,
        constant: None,
    }
}
