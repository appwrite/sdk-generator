//! `Parser::parseExpression()`: the Pratt loop.

use super::Parser;
use super::precedence;
use crate::ast::{Attr, Node};
use crate::error::Error;
use crate::token::{Token, TokenType};

impl Parser<'_> {
    /// Parses an expression whose operators bind at least as tightly as `precedence`.
    pub fn parse_expression(&mut self, precedence: i32) -> Result<Node, Error> {
        self.enter_nesting(0)?;
        self.depth += 1;
        let result = self.parse_expression_inner(precedence);
        self.depth -= 1;
        result
    }

    fn parse_expression_inner(&mut self, precedence: i32) -> Result<Node, Error> {
        let parsers = self.env.expression_parsers();
        let token = self.stream.current().clone();
        let mut expr = match self.prefix_parser_for(&token) {
            Some((id, parser)) => {
                self.stream.next()?;
                let node = parser.parse(self, token)?;
                precedence::check(self, parsers, id, node)?
            }
            None => {
                let literal = parsers.literal().ok_or_else(|| {
                    self.error("No literal expression parser is registered.", token.line())
                })?;
                literal.parse(self, token)?
            }
        };
        // Chains (`a + b + c`, `x|f|g`, `a.b.c`) build left-deep trees that evaluation recurses
        // over, so every link counts as one level.
        let mut chain = 0;
        loop {
            let token = self.stream.current().clone();
            if !token.test_type(TokenType::Operator) {
                break;
            }
            let Some((id, parser)) = parsers.infix(token.str_value()) else {
                break;
            };
            if parser.precedence() < precedence {
                break;
            }
            chain += 1;
            self.enter_nesting(chain)?;
            self.stream.next()?;
            let node = parser.parse(self, expr, token)?;
            expr = precedence::check(self, parsers, id, node)?;
        }
        Ok(expr)
    }

    fn prefix_parser_for(
        &self,
        token: &Token,
    ) -> Option<(
        super::operators::ParserId,
        std::sync::Arc<dyn super::operators::PrefixParser>,
    )> {
        if !token.test_type(TokenType::Operator) {
            return None;
        }
        self.env.expression_parsers().prefix(token.str_value())
    }

    /// `AbstractExpression::setExplicitParentheses()`.
    pub fn set_explicit_parentheses(mut node: Node) -> Node {
        node.set_attr("with_parentheses", Attr::Bool(true));
        node
    }
}
