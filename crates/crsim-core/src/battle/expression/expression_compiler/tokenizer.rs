//! The compiler's tokenizer, over the text's UTF-16 code units.
//!
//! Gotcha: a punctuation token is one code unit, so a non-BMP char splits into two; the error
//! message then carries U+FFFD for the lone surrogate.

use super::{ExpressionCompiler, Kind, Parse};
use crate::battle::expression::expression_error::ExpressionError;

const PAIRS: [&str; 6] = ["||", "&&", "==", "!=", "<=", ">="];

impl ExpressionCompiler<'_> {
    /// Reads the next token into the pending one; any code unit below 0x21 is whitespace.
    pub(super) fn advance(&mut self) -> Parse<()> {
        let text = &self.text;
        while self.cursor < text.len() && text[self.cursor] < 0x21 {
            self.cursor += 1;
        }
        if self.cursor >= text.len() {
            self.kind = Kind::End;
            self.token = String::new();
            return Ok(());
        }
        let c = text[self.cursor];
        let start = self.cursor;
        if is_digit(c) {
            while self.cursor < text.len() && is_digit(text[self.cursor]) {
                self.cursor += 1;
            }
            if self.cursor < text.len() && is_identifier_part(text[self.cursor]) {
                return Err(ExpressionError(
                    "Invalid number (extra characters after number)".into(),
                ));
            }
            self.kind = Kind::Number;
        } else if is_identifier_start(c) {
            while self.cursor < text.len() && is_identifier_part(text[self.cursor]) {
                self.cursor += 1;
            }
            self.kind = Kind::Symbol;
        } else {
            self.cursor += 1;
            if self.cursor < text.len() {
                let pair = &text[start..=self.cursor];
                if PAIRS
                    .iter()
                    .any(|p| p.encode_utf16().eq(pair.iter().copied()))
                {
                    self.cursor += 1;
                }
            }
            self.kind = Kind::Punctuation;
        }
        self.token = String::from_utf16_lossy(&text[start..self.cursor]);
        Ok(())
    }

    pub(super) fn at(&self, punctuation: &str) -> bool {
        self.kind == Kind::Punctuation && self.token == punctuation
    }

    pub(super) fn expect(&mut self, punctuation: &str) -> Parse<()> {
        if !self.at(punctuation) {
            return Err(ExpressionError(format!(
                "Expected '{punctuation}' but found '{}'",
                self.token
            )));
        }
        self.advance()
    }
}

fn is_digit(c: u16) -> bool {
    (u16::from(b'0')..=u16::from(b'9')).contains(&c)
}

/// A letter, the underscore, or the sigils `#` and `$`.
fn is_identifier_start(c: u16) -> bool {
    u8::try_from(c).is_ok_and(|b| b.is_ascii_alphabetic() || matches!(b, b'_' | b'#' | b'$'))
}

fn is_identifier_part(c: u16) -> bool {
    is_identifier_start(c) || is_digit(c)
}

/// A decimal literal as C's atoi reads it: into a long, saturating, then cut to 32 bits.
pub(super) fn atoi(digits: &str) -> i32 {
    digits.parse::<i64>().unwrap_or(i64::MAX) as i32
}
