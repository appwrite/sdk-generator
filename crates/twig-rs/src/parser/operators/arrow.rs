//! The arrow function operator `=>` (`ArrowExpressionParser`).

use super::InfixParser;
use crate::ast::{Node, expr};
use crate::error::Error;
use crate::parser::Parser;
use crate::token::Token;

/// `x => expr` and `(a, b) => expr`.
pub struct ArrowParser;

impl InfixParser for ArrowParser {
    fn name(&self) -> &str {
        "=>"
    }

    fn precedence(&self) -> i32 {
        250
    }

    fn description(&self) -> &str {
        "Arrow function (x => expr)"
    }

    fn parse(&self, parser: &mut Parser<'_>, left: Node, token: Token) -> Result<Node, Error> {
        // The body is independent of the surrounding precedence.
        let body = parser.parse_expression(0)?;
        expr::arrow_function(body, left, token.line())
    }
}
