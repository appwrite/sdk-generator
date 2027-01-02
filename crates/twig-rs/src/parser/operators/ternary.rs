//! The conditional operator `a ? b : c` (`ConditionalTernaryExpressionParser`).

use super::InfixParser;
use crate::ast::{Attr, Node, expr};
use crate::error::Error;
use crate::parser::Parser;
use crate::token::{Token, TokenType, Values};

pub struct TernaryParser;

impl InfixParser for TernaryParser {
    fn name(&self) -> &str {
        "?"
    }

    fn precedence(&self) -> i32 {
        0
    }

    fn description(&self) -> &str {
        "Conditional operator (a ? b : c)"
    }

    fn parse(&self, parser: &mut Parser<'_>, left: Node, token: Token) -> Result<Node, Error> {
        let then = parser.parse_expression(self.precedence())?;
        let otherwise = if parser
            .next_if(TokenType::Punctuation, Values::One(":"))?
            .is_some()
        {
            parser.parse_expression(self.precedence())?
        } else {
            expr::constant(Attr::Str(String::new()), token.line())
        };
        Ok(expr::conditional_ternary(
            left,
            then,
            otherwise,
            token.line(),
        ))
    }
}
