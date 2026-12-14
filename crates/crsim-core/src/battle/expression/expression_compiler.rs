//! Compiles expression columns into the words ExpressionEvaluator runs. The tokenizer and atoi are in `expression_compiler/tokenizer.rs`, symbols and calls in
//! `expression_compiler/symbol.rs`.
//!
//! Grammar, lowest precedence first, each level left-associative and emitting its operator after
//! both operands: or (`||`), and (`&&`), equality, relational, additive, multiply, unary (`-` `!`),
//! primary (parenthesis, number, true/false, symbol with optional arguments). With folding on,
//! every subtree without an environment call becomes its constant, except a division or modulo by
//! a constant zero, which is left to run.

mod symbol;
mod tokenizer;

use super::expression::{self as op, Expression};
use super::expression_environment::ExpressionEnvironment;
use super::expression_evaluator;
use super::expression_error::ExpressionError;

type Parse<T> = Result<T, ExpressionError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    End,
    Number,
    Symbol,
    Punctuation,
}

/// One compiled subtree: its words, and its value when it is a constant the fold may use.
struct Node {
    code: Vec<i32>,
    constant: Option<i32>,
}

impl Node {
    fn of(value: i32) -> Node {
        Node {
            code: vec![op::PUSH, value],
            constant: Some(value),
        }
    }
}

pub struct ExpressionCompiler<'a> {
    text: Vec<u16>,
    environment: Option<&'a dyn ExpressionEnvironment>,
    fold: bool,
    cursor: usize,
    kind: Kind,
    token: String,
}

/// Compiles with folding on and an empty string refused.
pub fn compile(text: &str, environment: Option<&dyn ExpressionEnvironment>) -> Parse<Expression> {
    compile_with(text, environment, false, true)
}

pub fn compile_with(
    text: &str,
    environment: Option<&dyn ExpressionEnvironment>,
    allow_empty: bool,
    fold: bool,
) -> Parse<Expression> {
    let mut compiler = ExpressionCompiler {
        text: text.encode_utf16().collect(),
        environment,
        fold,
        cursor: 0,
        kind: Kind::End,
        token: String::new(),
    };
    compiler.advance()?;
    if compiler.kind == Kind::End {
        if !allow_empty {
            return Err(ExpressionError("Empty expression".into()));
        }
        return Ok(build(vec![op::PUSH, 0]));
    }
    let node = compiler.or()?;
    if compiler.kind != Kind::End {
        return Err(ExpressionError(format!(
            "Unexpected '{}' after the expression",
            compiler.token
        )));
    }
    Ok(build(node.code))
}

fn build(words: Vec<i32>) -> Expression {
    let depth = max_depth(&words);
    Expression::new(words, depth)
}

/// The deepest the value stack goes while the code runs.
fn max_depth(code: &[i32]) -> i32 {
    let mut depth = 0i32;
    let mut max = 0i32;
    let mut i = 0usize;
    while i < code.len() {
        let word = code[i];
        if word == op::PUSH {
            depth += 1;
            i += 2;
        } else if word == op::BUILTIN || word == op::CALL {
            depth += 1 - code[i + 2];
            i += 3;
        } else if word == op::NEGATE || word == op::NOT {
            i += 1;
        } else {
            depth -= 1;
            i += 1;
        }
        max = max.max(depth);
    }
    max
}

impl ExpressionCompiler<'_> {
    fn or(&mut self) -> Parse<Node> {
        let mut left = self.and()?;
        while self.at("||") {
            self.advance()?;
            let right = self.and()?;
            left = self.binary(left, right, op::OR);
        }
        Ok(left)
    }

    fn and(&mut self) -> Parse<Node> {
        let mut left = self.equality()?;
        while self.at("&&") {
            self.advance()?;
            let right = self.equality()?;
            left = self.binary(left, right, op::AND);
        }
        Ok(left)
    }

    fn equality(&mut self) -> Parse<Node> {
        let mut left = self.relational()?;
        while self.at("==") || self.at("!=") {
            let word = if self.at("==") {
                op::EQUAL
            } else {
                op::NOT_EQUAL
            };
            self.advance()?;
            let right = self.relational()?;
            left = self.binary(left, right, word);
        }
        Ok(left)
    }

    fn relational(&mut self) -> Parse<Node> {
        let mut left = self.additive()?;
        while self.at("<") || self.at("<=") || self.at(">") || self.at(">=") {
            let word = match self.token.as_str() {
                "<" => op::LESS,
                "<=" => op::LESS_OR_EQUAL,
                ">" => op::GREATER,
                _ => op::GREATER_OR_EQUAL,
            };
            self.advance()?;
            let right = self.additive()?;
            left = self.binary(left, right, word);
        }
        Ok(left)
    }

    fn additive(&mut self) -> Parse<Node> {
        let mut left = self.multiply()?;
        while self.at("+") || self.at("-") {
            let word = if self.at("+") { op::ADD } else { op::SUBTRACT };
            self.advance()?;
            let right = self.multiply()?;
            left = self.binary(left, right, word);
        }
        Ok(left)
    }

    fn multiply(&mut self) -> Parse<Node> {
        let mut left = self.unary()?;
        while self.at("*") || self.at("/") || self.at("%") {
            let word = match self.token.as_str() {
                "*" => op::MULTIPLY,
                "/" => op::DIVIDE,
                _ => op::MODULO,
            };
            self.advance()?;
            let right = self.unary()?;
            left = self.binary(left, right, word);
        }
        Ok(left)
    }

    fn unary(&mut self) -> Parse<Node> {
        if self.at("-") || self.at("!") {
            let word = if self.at("-") { op::NEGATE } else { op::NOT };
            self.advance()?;
            let mut operand = self.unary()?;
            if let (true, Some(v)) = (self.fold, operand.constant) {
                return Ok(Node::of(if word == op::NEGATE {
                    v.wrapping_neg()
                } else {
                    i32::from(v == 0)
                }));
            }
            operand.code.push(word);
            return Ok(Node {
                code: operand.code,
                constant: None,
            });
        }
        self.primary()
    }

    fn primary(&mut self) -> Parse<Node> {
        if self.at("(") {
            self.advance()?;
            let inner = self.or()?;
            self.expect(")")?;
            return Ok(inner);
        }
        if self.kind == Kind::Number {
            let value = tokenizer::atoi(&self.token);
            self.advance()?;
            return Ok(Node::of(value));
        }
        if self.kind == Kind::Symbol {
            let name = std::mem::take(&mut self.token);
            self.advance()?;
            return match name.as_str() {
                "true" => Ok(Node::of(1)),
                "false" => Ok(Node::of(0)),
                _ => self.symbol(&name),
            };
        }
        Err(ExpressionError(if self.kind == Kind::End {
            "Unexpected end of expression".into()
        } else {
            format!("Unexpected '{}'", self.token)
        }))
    }

    /// Emits a binary operator after both operands, or folds two constants into one.
    fn binary(&self, left: Node, right: Node, word: i32) -> Node {
        let by_zero = (word == op::DIVIDE || word == op::MODULO) && right.constant == Some(0);
        if let (true, Some(l), Some(r), false) = (self.fold, left.constant, right.constant, by_zero)
        {
            return Node::of(expression_evaluator::apply(word, l, r));
        }
        let mut code = left.code;
        code.extend(right.code);
        code.push(word);
        Node {
            code,
            constant: None,
        }
    }
}
